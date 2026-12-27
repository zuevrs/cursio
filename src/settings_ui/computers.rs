//! What the settings do with a computer besides listing it: put this build of Cursio on it (and go back to the one before),
//! make its ports ports of this Mac, send it a file and fetch one from it. The row of a computer is in the parent module;
//! what is under it, and what the buttons do, is here.

use super::computers_check::{Errand, Phase, Target, ends_the_press, still_there};
use super::*;
use crate::far::{Far, Question};
use crate::loadmeter::{self, MeterState, Reading, Ring, Sampler};
use crate::{forward, remote_update, transfer};
use futures::StreamExt as _;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use crate::design::{Form, Lit, Shaped};

/// Key in `meters` for this computer's own readings.
pub(super) const THIS_MAC_KEY: &str = "__this_mac__";

/// The fold behind the list and the form: its name to the scripts is `settings-advanced-computers`.
pub(super) const MORE_ID: &str = "computers";

/// How tall the room for what a computer says about itself is once it has been asked: the one sentence, of up to two lines of 17
/// points (a narrow card, or a long host, takes the second), with the one button beside it, which is 28 high. It is kept from the
/// press that asks (`reach` marks the computer in the same call) and not before: a computer that was never asked has none and is one
/// line (`P2-11`), and a computer that answers that it is ready has no more to say and gives the room back.
pub(super) const ANSWER_ROOM: f32 = 34.0;

/// What the button that puts Cursio on a computer says when it is rested on: what it does, since the strip has room for one sentence.
const INSTALL_TOOLTIP: &str = tr_const!("Copies this Cursio to ~/.local/bin/cursio, if the computer is the same kind");

/// What the row `Only online` says under its title (his A1046c), and what the search matches it against: the page's row and the search's table share them. The line says what the switch does in the page's one
/// sentence: no full stop, no more than 72 letters.
pub(super) fn only_online_about() -> &'static str {
    tr!("The tab list leaves out the computers that are not connected")
}
pub(super) const ONLY_ONLINE_WORDS: &str =
    "only online computers computer connected not connected offline unreachable hide hidden leave out list tabs sidebar ssh machines hosts reachable show every all";

/// What the list says under its card while this Mac is the only computer: the sentence and an address to type as a real one looks (`no_computers_state`).
const NO_COMPUTERS: &str = tr_const!("No other computers yet");
const NO_COMPUTERS_EXAMPLE: &str = "me@studio.local";

/// Where the words under the line of a computer start: under its name, past the dot and the gap after it.
pub(super) const UNDER_NAME: f32 = controls::MD + 8.0 + controls::MD;

/// How often reached computers and this Mac are asked for load readings while the Computers page is open.
const METERS_INTERVAL: Duration = Duration::from_secs(5);

/// How tall the line of words over the names that ssh knows is.
const SUGGESTION_LINE: f32 = 17.0;
/// How far the words over the names are from them.
const SUGGESTION_GAP: f32 = 4.0;

/// How far under the card of the list the button that adds a computer stands (and the form that takes its place): less than half the room between the sections of a page, so that it is read
/// as the last line of the list and not as the first of the fold under it.
const ADD_UNDER_LIST: f32 = 8.0;

/// What the line of a computer says (`computer_line`).
struct Line {
    /// What the probe names of the line end in: the index of the computer in the config, or `this-mac`.
    probe: String,
    /// What the open state of the line is kept under: the name of the computer, or `THIS_MAC_KEY`.
    key: String,
    name: String,
    /// Where ssh goes, when that is not the name already.
    host: Option<String>,
    /// The one word of how it stands and the colour of the word; none for a computer that was never asked, and for one that needs nothing said (`says_how_it_stands`).
    state: Option<(String, Hsla)>,
    /// The colour of the dot before the name; none where the line says nothing of how it stands, and then the dot's room stays so that the name does not move.
    dot: Option<Hsla>,
}

/// Whether the line of a computer says how it stands, with a dot before its name and a word at the right. A computer that answers (`Standing::Reached`) is fine, and a line that is fine says
/// nothing, as the lines of Rex do (his A1152g, «точка только когда нужно внимание или нет связи»); the dot and the word are for what asks to be seen: a computer that is not reached or needs something
/// done, one that is being asked or put right (it is on its way to one of those), and one that was disconnected, which holds nothing whatever it said when it was last asked. A computer that was
/// never asked has no standing: its line is as it was, a quiet dot and its `Check`, and no word.
fn says_how_it_stands(disconnected: bool, standing: Option<&Standing>) -> bool {
    disconnected || !matches!(standing, Some(Standing::Reached(_)))
}

/// What the strip of a computer offers to do about what it says.
pub(super) enum Mend {
    /// Ask it again.
    TryAgain,
    /// Copy Cursio to it.
    Install,
    /// Send it its magic packet, and ask it again.
    Wake(crate::wake::WakeInfo),
    /// Put this build of Cursio on it.
    Update,
    /// Open the line to the advice that stands under it, for a refusal that a second try does not mend.
    SeeHow,
    /// Type the ssh line of the computer into a new Terminal tab, for a login that only a person can make: Cursio's own ssh never asks for a password, a passphrase or a yes
    /// (`remote::setup_line`). It carries the line.
    SetUp(String),
    /// Give up the check that is on its way: the line goes back to what it said before it.
    Stop,
}

/// What a computer says under its line when it has something to say: one sentence and the one thing to do about it, and, for the open
/// part under the line, the longer advice and what ssh said as it came.
pub(super) struct Told {
    pub(super) sentence: String,
    /// Red for what a person has to mend, amber for what can wait, quiet for what is under way.
    pub(super) color: Hsla,
    pub(super) mend: Option<Mend>,
    /// What to do, when that is longer than the sentence (`remote::row_state` has it).
    pub(super) how: Option<String>,
    /// What ssh said, as it came.
    pub(super) details: Option<String>,
}

/// What a failure says is wrong, when it is one of the things that a person has to see to. That Cursio is not there counts by the
/// words that say so as well as by the ones of the shell.
pub(super) fn failed_needs(why: &str) -> Option<remote::Needs> {
    remote::needs_of(why).or_else(|| remote::is_missing(why).then_some(remote::Needs::Cursio))
}

/// Whether a computer has no agent on it: every one that was looked for is absent there. A list with nothing in it says nothing of the computer (the look found nothing to name).
pub(super) fn has_no_agent(entries: &[welcome::Entry]) -> bool {
    !entries.is_empty() && entries.iter().all(|entry| entry.standing == welcome::Standing::Absent)
}

/// What a computer that has no agent on it says: where to get one. Cursio puts none there by itself (nothing is installed on another computer without the person's word, which is the lines
/// of Settings, Agents typed at a Terminal on it).
pub(super) fn no_agent_there(name: &str) -> String {
    tr_f!("No agent found on {name}. Install one in a Terminal there: Settings, Agents shows how.", name = controls::Host::Computer(name).in_a_sentence())
}

/// The refusal that is about the name and not about the address: it stands under the name's box, and every other one under the
/// address's (P3-18 of the third audit: "That address is not valid" stood under the name box, two lines from the address it was about).
pub(super) const NAME_TAKEN: &str = tr_const!("There is one with that name already");

/// A sentence for a place that may wrap it: its last two words are joined by a no-break space, so that no word is left alone on the
/// last line (P3-16 of the third audit: at 640 points `is.` stood by itself under "Cursio is not on that computer. Install it,
/// or tell Cursio where it").
pub(super) fn glued_end(text: &str) -> String {
    match text.rsplit_once(' ') {
        Some((front, last)) => format!("{front}\u{a0}{last}"),
        None => text.to_string(),
    }
}

/// Why a press on Add adds nothing: the one sentence that says it, and whether the name it stopped on was made from the address
/// (then the field for a name is opened, since the name is what is to be changed).
pub(super) struct Refused {
    pub(super) note: String,
    pub(super) name_made: bool,
}

/// What the form says when nothing is in the address box. It names both forms `remote::is_place` takes, as the box's hint does
/// (`page_words::MACHINE_HOST_HINT`).
pub(super) const ADDRESS_MISSING: &str = tr_const!("Say where ssh goes: user@host, or a name from your ssh config");

/// What the form says of an address that is no place (a space in it, a dash at its start, a user with no host). It names the same two
/// forms and not only `not valid`, so that the person knows what to write. One line at 640 points: the row under the box is one line
/// tall (`NOTE_HEIGHT`) and a second line would stand over what is under it.
pub(super) const ADDRESS_NOT_VALID: &str = tr_const!("That address is not valid: use user@host or an ssh config name");

/// How much of a name `address_taken` shows: the line under the box is one line at 640 points, and a name may be of wide letters.
const ADDRESS_TAKEN_NAME_MOST: usize = 18;

/// What the form says when the address is one that was added already: under which name, so that a person who cannot find the
/// computer knows what to look for. It stands right under the address box, so it does not say `address` again. The name is the
/// person's own and may be of any length or of emoji, so it is cut between whole clusters (`graphemes::head`) and ends with an
/// ellipsis where it was cut.
pub(super) fn address_taken(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        return tr!("Already added").to_string();
    }
    let shown = crate::graphemes::head(name, ADDRESS_TAKEN_NAME_MOST);
    if shown.len() < name.len() {
        tr_f!("Already added as {}\u{2026}", shown.trim_end())
    } else {
        tr_f!("Already added as {shown}", shown = shown)
    }
}

/// A name that was typed, cut as a heading says it (b961): a name is read in a chip of the bar and in the heading of a computer in the list of
/// tabs, and that heading cuts the name of this Mac at `sidebar::THIS_MAC_NAME_MOST` letters, so a typed name stops where it does. A longer one
/// is cut between whole clusters (`graphemes::head`) and ends with an ellipsis, as a tab's name does (`tabs::clean_name`), so that the cut says it
/// is one; the ellipsis is one of the letters. Where ssh goes is never cut.
pub(super) fn cut_name(name: &str) -> String {
    let most = crate::sidebar::THIS_MAC_NAME_MOST;
    if crate::graphemes::head(name, most).len() == name.len() {
        return name.to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(name, most - 1).trim_end())
}

/// Whether two names of computers are one name to the file: the words of a name are one word (a dash is a space), in the one form of the letters (`fold::lower`). The file finds a computer by its name so,
/// for a rename and for every other change that names one, so two computers that have one name would be changed one for the other.
pub(super) fn same_name(a: &str, b: &str) -> bool {
    crate::fold::held(a) == crate::fold::held(b)
}

/// What a press on Add makes of what is in the fields: the name and the place to add, or why it adds nothing. A name that was
/// left empty is made from the place (`name_from_host`). The same place under another name is the same computer twice, so it is
/// refused and the computer that has it is named; that comes before the name's own refusal, because a person who typed the same address
/// again is told which one it is, and not asked to find another name for it.
pub(super) fn machine_to_add(name: &str, host: &str, existing: &[MachineConfig]) -> Result<(String, String), Refused> {
    let (name, host) = (name.trim(), host.trim());
    if host.is_empty() {
        return Err(Refused { note: tr!(ADDRESS_MISSING).to_string(), name_made: false });
    }
    if remote::is_place(host)
        && let Some(one) = existing.iter().find(|one| one.host.trim().eq_ignore_ascii_case(host))
    {
        return Err(Refused { note: address_taken(&one.name), name_made: false });
    }
    let name_made = name.is_empty();
    let name = if name_made { name_from_host(host) } else { cut_name(name) };
    if !name.is_empty() && existing.iter().any(|one| same_name(&one.name, &name)) {
        return Err(Refused { note: tr!(NAME_TAKEN).to_string(), name_made });
    }
    if name.is_empty() || !remote::is_place(host) {
        return Err(Refused { note: tr!(ADDRESS_NOT_VALID).to_string(), name_made: false });
    }
    Ok((name, host.to_string()))
}

/// The longest name that is made from an address (b903): a name is read in a chip of the bar and in the heading of a computer in the list of
/// tabs, and that heading cuts the name of this Mac at this many letters (`sidebar::this_mac_label`), so a made name stops where it does.
/// An address has no such limit (a valid one may be 5,000 letters, and where ssh goes is never cut), and a name of that length was made of it.
pub(super) const MADE_NAME_MOST: usize = crate::sidebar::THIS_MAC_NAME_MOST;

/// What a computer is called when its name was left empty: where ssh goes, without the user and the domain (`me@devbox.example.com`
/// is `devbox`). An address of numbers is kept whole. A name over `MADE_NAME_MOST` is cut between whole clusters and ends with an ellipsis, as
/// a tab's name does (`tabs::clean_name`), so that the cut says it is one and the person sees at once that the name was made short.
pub(super) fn name_from_host(host: &str) -> String {
    let bare = host.trim().rsplit('@').next().unwrap_or("").trim();
    let made = if bare.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ':') {
        bare
    } else {
        bare.split('.').next().unwrap_or(bare)
    };
    if crate::graphemes::head(made, MADE_NAME_MOST).len() == made.len() {
        return made.to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(made, MADE_NAME_MOST - 1).trim_end())
}

/// What is to be done to a computer when something outside the settings asks for it (the palette, a banner).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Computing {
    /// This build of Cursio put on it.
    Update,
    /// A port of it made a port of this Mac: the form for it is shown.
    Forward,
    /// A file sent to it: the form is shown.
    Send,
    /// A file fetched from it: the form is shown.
    Fetch,
    /// A file of it that was picked in the files of a project there, fetched: the form is shown, with the file in it.
    Download(String),
    /// Its line, open: what the computer says of itself and what can be done to it (`Edit` of the menu of its heading in the list, b3339).
    Show,
    /// A file of this Mac that was picked for a folder of that computer (in the files of a project there): the form is shown with both in it, and the file goes when `Send file` is pressed.
    Upload { file: String, folder: String },
}

/// The part of a computer's row that is open under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Block {
    Ports,
    Files,
}

/// How an update of Cursio on a computer, or the going back, stands.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Updating {
    Busy(String),
    /// It is done; `reconnect` is whether what is open there still runs the build before.
    Done { words: String, reconnect: bool },
    Failed(String),
    /// `Reconnect now` was pressed and the window has not said how it went. The number is which press it was (an errand number, with the host that it asked kept beside it: `Errand::Reconnect`), so that
    /// the time given to an earlier one never ends a later one.
    Reconnecting(u64),
}

impl Updating {
    /// Whether something runs under the row that is not done: a second press of an update, or a roll back, waits for it.
    pub(super) fn is_busy(&self) -> bool {
        matches!(self, Updating::Busy(_) | Updating::Reconnecting(_))
    }
}

/// How long a `Reconnect now` may go without an answer from the window: a connection is given 25 seconds to be made (`remote::CONNECT`) and a person may be asked a login by ssh on top of it,
/// so what has not come in a minute is not told as going on.
pub(super) const RECONNECT_WITHIN: Duration = Duration::from_secs(60);

/// How a `Reconnect now` ended, as the window tells the page (or as the time given to it ran out).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reconnect {
    /// The connection to the computer was made again.
    Connected,
    /// No window of that computer was open: there was nothing to let go of.
    NotOpen,
    /// The computer was let go of and is not open now: it was closed while it was reached, or it is not in the file any more.
    Closed,
    /// The connection could not be made, and ssh's own words say why.
    Failed(String),
    /// Nothing came in the time given.
    TookLong,
}

/// What the row of an update says once a press of `Reconnect now` has an end. None where no reconnect is on its way (a connection that was made for another reason), or where the end is of an
/// earlier press (`attempt`: the press that the end belongs to, none for what the window tells) than the one that stands. The row never keeps the chip: the press was taken, and the
/// window of the computer has its own way to try again.
pub(super) fn after_reconnect(state: Option<&Updating>, attempt: Option<u64>, name: &str, end: Reconnect) -> Option<Updating> {
    let Some(Updating::Reconnecting(asked)) = state else { return None };
    if attempt.is_some_and(|attempt| attempt != *asked) {
        return None;
    }
    // The name is the config's text, whatever it is: it is said as a line of words.
    let name = remote::one_line(name);
    Some(match end {
        Reconnect::Connected => Updating::Done { words: tr_f!("Reconnected to {name}.", name = name), reconnect: false },
        Reconnect::NotOpen => Updating::Done {
            words: tr_f!("{name} is not open in a window, so there was nothing to reconnect. The next connection to it uses the new build.", name = name),
            reconnect: false,
        },
        Reconnect::Closed => Updating::Done { words: tr_f!("{name} was closed before it was reconnected.", name = name), reconnect: false },
        Reconnect::Failed(why) => Updating::Failed(tr_f!("{name} did not reconnect: {why}", name = name, why = why)),
        Reconnect::TookLong => Updating::Done { words: tr_f!("{name} has not answered yet: the connection goes on in its window.", name = name), reconnect: false },
    })
}

/// What the thread that does an update says on the way.
enum Progress {
    Step(remote_update::Step),
    Done(Result<remote_update::Outcome, String>),
}

/// What the job that moves a file says to the sheet: how many bytes have gone, and as its last word how it ended. A job says its end whatever it came to, so a channel that closes with no end is a job that is gone.
type News = Result<u64, Result<(), transfer::Failure>>;

/// The one file that is being sent or fetched, or was just. Each file that is asked about has a number (`op`, from `Extras::next_move`), and what comes back from the far end or from the job that moves it says
/// the number that it is for: what is for another file than the one that stands here is no word about this one.
enum Moving {
    /// The far end is asked what is at the place.
    Preparing { machine: String, op: u64 },
    /// There is something to say yes to first.
    Confirming { machine: String, plan: transfer::Plan, op: u64 },
    Underway { machine: String, plan: transfer::Plan, done: u64, cancel: Arc<AtomicBool>, op: u64 },
    Finished { machine: String, words: String, failed: bool },
}

impl Moving {
    fn machine(&self) -> &str {
        match self {
            Moving::Preparing { machine, .. } | Moving::Confirming { machine, .. } | Moving::Underway { machine, .. } | Moving::Finished { machine, .. } => machine,
        }
    }
}

/// Whether a file holds the sheet: the far end is being asked about it, or it is on its way. A question that waits for a yes, and the words of what has ended, are taken over by the next press.
fn is_live(moving: Option<&Moving>) -> bool {
    matches!(moving, Some(Moving::Preparing { .. } | Moving::Underway { .. }))
}

/// What the sheet says of a file that was not gone on with because its Computer is reached another way than when the far end was asked.
fn changed_words(name: &str) -> String {
    tr_f!("{name} was changed while you looked: nothing was moved. Send or fetch again to see what is there now.", name = remote::one_line(name))
}

/// The lines that say where a file goes, for the person to read before it goes and while it goes: its name and size, and the computer and the whole folder that it comes from and goes to.
/// `computer` is the other computer, by its name; this one is said as the lists say it.
fn route_lines(plan: &transfer::Plan, computer: &str) -> [String; 3] {
    let route = plan.route(&remote::one_line(computer), crate::this_computer::in_a_list());
    [
        tr_f!("{name} ({size})", name = route.name, size = crate::figures::size_words(route.size)),
        tr_f!("From: {computer}, {folder}", computer = route.from_computer, folder = route.from_folder),
        tr_f!("To: {computer}, {folder}", computer = route.to_computer, folder = route.to_folder),
    ]
}

/// What a folder on the far disk holds, as asked for the path that is typed.
struct Listing {
    machine: String,
    /// The folder part of what was typed.
    folder: String,
    items: Vec<(String, bool)>,
}

/// A far end that no one answers for: what a window test asks about folders, so that nothing is dialled.
#[cfg(test)]
fn no_far(name: &str) -> Arc<Far> {
    let dial: crate::far::Dial = Arc::new(|| Err(std::io::Error::other("no computer stands behind this test")));
    Far::over(name.to_string(), Duration::from_secs(3600), dial)
}

/// Whether the settings are redrawn now and then for the computers: while a block is open (the state of a forward changes by
/// itself), while an update runs (`updating` is how many) and while a file is on its way. Not while all are at rest: a window of
/// the settings that is left open would be drawn twice a second for nothing.
fn keeps_redrawing(open: bool, updating: usize, moving: bool) -> bool {
    open || updating > 0 || moving
}

/// What the settings keep for the computers' rows.
pub(super) struct Extras {
    updates: HashMap<String, Updating>,
    /// The build that going back would run, for each computer that has one.
    previous: HashMap<String, String>,
    /// Why the packet of `Wake` could not leave this Mac, for the computer it was pressed for: said under its line until it is asked again.
    wake_failed: HashMap<String, String>,
    open: Option<(String, Block)>,
    port_here: Entity<Field>,
    port_there: Entity<Field>,
    port_label: Entity<Field>,
    port_note: Option<String>,
    path_here: Entity<Field>,
    path_there: Entity<Field>,
    moving: Option<Moving>,
    /// How many files the sheet was asked to move in this run: the number of the last one (`Moving`'s `op`).
    moves: u64,
    far: Option<(String, Arc<Far>)>,
    home: HashMap<String, String>,
    listing: Option<Listing>,
    /// How a window test makes the connection to a computer (about its folders, about its load): a far end of the test's own, which says what the test makes it say. A test that has none gets a far end that
    /// nobody answers for (`no_far`), so that no test dials a computer.
    #[cfg(test)]
    far_for: Option<Arc<dyn Fn(&MachineConfig) -> Arc<Far> + Send + Sync>>,
    /// Redraws now and then while a block is open: the states of forwards change by themselves.
    watching: Option<Task<()>>,
    /// In-memory ring of the last 10 load readings per computer (and `THIS_MAC_KEY`).
    pub(super) meters: HashMap<String, Ring>,
    /// Computers that have a load question in flight right now, each with the number of that question: a slow answer never queues a second question, and an answer is taken only while the number that it
    /// brings is the one that stands here (`SettingsView::metered`). The question that is on its way to this Mac stands under `THIS_MAC_KEY`, as `0`.
    meters_in_flight: HashMap<String, u64>,
    /// How many load questions of computers were asked in this run: the number of the last one.
    meters_asked: u64,
    /// Long-lived `Far` connections per computer so `cursio --far` keeps its previous CPU ticks across 5-second polls.
    meter_fars: HashMap<String, Arc<Far>>,
    /// In-process sampler for this Mac, asked off the window thread.
    local_sampler: Arc<Mutex<Sampler>>,
    /// Background 5-second polling task while `Page::Computers` is open; dropped when the page is left.
    pub(super) meters_polling: Option<Task<()>>,
    /// Optional clock override (Unix seconds) for window tests.
    pub(super) meters_clock: Option<i64>,
    /// Computers whose line is pressed open: what there is to say of each is under its line (`THIS_MAC_KEY` is this Mac).
    pub(super) unfolded: HashSet<String>,
    /// Computers whose `Details` (what ssh said, as it came) are shown in the open part.
    pub(super) details_open: HashSet<String>,
    /// Whether the form that adds a computer is open (`Add a computer` was pressed): until then the page has the one button under the list.
    pub(super) adding: bool,
    /// Whether the name of a computer to add is asked for: left alone it is made from where ssh goes, and it is asked for where that name is taken (or a name was typed).
    pub(super) name_open: bool,
    /// The row menu open for a reached computer, and the window position it was opened at.
    pub(super) menu: Option<(String, gpui_kit::Point<gpui_kit::Pixels>)>,
    /// The computer whose line is lit while another is carried over the list: the one that the carried line would take the place of.
    pub(super) over: Option<String>,
    /// The computer whose name is being changed (`Rename` under its line), the box that holds the new name, and why the name that was typed is not taken
    /// (`computer_rename`).
    pub(super) renaming: Option<String>,
    pub(super) rename: Entity<Field>,
    pub(super) rename_note: Option<String>,
    /// The computer that a folder is being typed for in the form of its Manager work (`Allow new work…` and `Add a folder…`, `computer_work_rows`), the box that holds the folder, and why what was typed
    /// is not taken.
    pub(super) allowing: Option<String>,
    pub(super) allow: Entity<Field>,
    pub(super) allow_note: Option<String>,
    /// The folder that was sent from that form for a computer, and the computer: until the file says it has it, the next press of the button that opens the form puts it back in the box, so a write that
    /// failed is tried again without typing it twice.
    pub(super) allow_last: Option<(String, String)>,
    /// How many workers a computer had before it was taken back, for as long as the window is open: the file says none for it meanwhile, and the switch allows it again with the number it had.
    pub(super) work_before: HashMap<String, u32>,
    /// The block of the agent that ssh asks for keys: its field (`ssh_agent_block.rs`).
    pub(super) agent: super::ssh_agent_block::Agent,
    /// The field over the list of computers that narrows it from five computers (`computer_looks_rows.rs`, b3511).
    pub(super) filter: Entity<Field>,
    /// The checks that are on their way, one for each computer (`computers_check.rs`).
    pub(super) checks: super::computers_check::Ledger,
    /// How a computer is asked: ssh in the app, a stand-in in a test.
    pub(super) transport: super::computers_check::Transport,
    /// How long a check is waited for before the computer is said not to have answered.
    pub(super) within: Duration,
    /// When each computer last answered, in this run: only what a check saw, never a guess.
    pub(super) heard: HashMap<String, std::time::SystemTime>,
    /// The computer that the form is asking before it saves it.
    pub(super) candidate: Option<super::computers_check::Candidate>,
    _changes: Vec<Subscription>,
}

impl Extras {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Extras {
        let field = |hint: &str, window: &mut Window, cx: &mut Context<SettingsView>| cx.new(|cx| Field::new(hint.to_string(), theme, 13.0, window, cx));
        let port_here = field(tr!("Port here"), window, cx);
        let port_there = field(tr!("Same port there"), window, cx);
        let port_label = field(tr!("Label, if any"), window, cx);
        let path_here = field(&tr_f!("On {}: a file to send, or the folder to fetch into (Downloads)", crate::this_computer::in_a_sentence()), window, cx);
        let path_there = field(tr!("On that computer: where it goes, or the file to fetch"), window, cx);
        let rename = field(tr!("New name"), window, cx);
        let allow = field(tr!("A folder on that computer that holds a clone of a project"), window, cx);
        let filter = field(tr!("Filter computers"), window, cx);
        let agent = super::ssh_agent_block::Agent::new(theme, window, cx);
        let changes = vec![cx.subscribe(&path_there, |this, _, _: &FieldEvent, cx| this.look_far(cx))];
        // Only a scripted picture touches them before the page is open (it shows one reading of this Mac that never changes).
        #[cfg_attr(not(feature = "offscreen"), allow(unused_mut))]
        let mut local_sampler = Sampler::here();
        #[cfg_attr(not(feature = "offscreen"), allow(unused_mut))]
        let mut meters = HashMap::new();
        #[cfg(feature = "offscreen")]
        if crate::widgets::deterministic_clock() {
            let mut ring = Ring::default();
            let _ = local_sampler.sample_at(loadmeter::now_unix() - 5);
            if let Some(reading) = local_sampler.sample_at(loadmeter::now_unix()) {
                ring.push(reading);
            }
            meters.insert(THIS_MAC_KEY.to_string(), ring);
        }
        Extras {
            updates: HashMap::new(),
            previous: HashMap::new(),
            wake_failed: HashMap::new(),
            open: None,
            port_here,
            port_there,
            port_label,
            port_note: None,
            path_here,
            path_there,
            moving: None,
            moves: 0,
            far: None,
            home: HashMap::new(),
            listing: None,
            #[cfg(test)]
            far_for: None,
            watching: None,
            meters,
            meters_in_flight: HashMap::new(),
            meters_asked: 0,
            meter_fars: HashMap::new(),
            local_sampler: Arc::new(Mutex::new(local_sampler)),
            meters_polling: None,
            meters_clock: None,
            unfolded: HashSet::new(),
            details_open: HashSet::new(),
            adding: false,
            name_open: false,
            menu: None,
            over: None,
            renaming: None,
            rename,
            rename_note: None,
            allowing: None,
            allow,
            allow_note: None,
            allow_last: None,
            work_before: HashMap::new(),
            agent,
            filter,
            checks: Default::default(),
            transport: super::computers_check::ssh(),
            within: super::computers_check::WITHIN,
            heard: HashMap::new(),
            candidate: None,
            _changes: changes,
        }
    }

    /// Whether something under a computer changes by itself and is to be redrawn now and then: a block that is open (the state of
    /// a forward), an update that runs, a file that is on its way or is being asked about.
    fn is_changing(&self) -> bool {
        let updating = self.updates.values().filter(|state| state.is_busy()).count();
        let moving = is_live(self.moving.as_ref());
        keeps_redrawing(self.open.is_some(), updating, moving)
    }

    fn fields(&self, block: Block) -> Vec<&Entity<Field>> {
        match block {
            Block::Ports => vec![&self.port_here, &self.port_there, &self.port_label],
            Block::Files => vec![&self.path_here, &self.path_there],
        }
    }

    pub(super) fn all_fields(&self) -> [&Entity<Field>; 9] {
        [&self.port_here, &self.port_there, &self.port_label, &self.path_here, &self.path_there, &self.rename, &self.agent.path, &self.filter, &self.allow]
    }

    /// Whether the keyboard is in one of the fields of a block, in the box that a computer is renamed in, or in the box that takes a folder for its Manager work.
    pub(super) fn is_typing(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.rename.read(cx).focus.is_focused(window)
            || self.allow.read(cx).focus.is_focused(window)
            || [Block::Ports, Block::Files].iter().any(|block| self.fields(*block).iter().any(|field| field.read(cx).focus.is_focused(window)))
            || self.agent.path.read(cx).focus.is_focused(window)
            || self.filter.read(cx).focus.is_focused(window)
    }

    /// What was learned about the builds of a computer when it answered.
    pub(super) fn learned(&mut self, name: &str, there: Option<&remote_update::There>) {
        // The computer answered, one way or the other: what was said of a wake that went nowhere is old.
        self.wake_failed.remove(name);
        match there.and_then(remote_update::There::previous_build) {
            Some(build) => self.previous.insert(name.to_string(), build.to_string()),
            None => self.previous.remove(name),
        };
    }

    /// `name` is not on the list any more, or is reached another way: what its checks brought back (when it last answered, the build that going back would run, why a wake
    /// left nothing of this Mac), what is on its way to it (a check, Cursio being put on it, a look at its agents, an agent being set up, an update), how its update stood (the words
    /// under its line, the offer to reconnect) and the failure that was being told (a wake that was sent, what Tailscale said of the host) are of the computer that was there. They are
    /// let go, so that the computer that stands under the name next is asked for itself and shows nothing of the other, and what the old one answers when its errand ends is put on
    /// nothing (`SettingsView::checked`, `SettingsView::errand_landed`, `SettingsView::updated`).
    pub(super) fn let_go_answers(&mut self, name: &str) {
        self.checks.forget(name);
        self.updates.remove(name);
        self.heard.remove(name);
        self.previous.remove(name);
        self.wake_failed.remove(name);
        crate::wake::clear_sent(name);
        crate::tailscale::clear_episode(name);
    }

    /// What it was doing to a computer that is no longer listed is forgotten.
    pub(super) fn forget(&mut self, name: &str) {
        self.let_go_answers(name);
        self.let_go_meters(name);
        self.unfolded.remove(name);
        self.details_open.remove(name);
        if self.over.as_deref() == Some(name) {
            self.over = None;
        }
        if self.menu.as_ref().is_some_and(|(open, _)| open == name) {
            self.menu = None;
        }
        if self.open.as_ref().is_some_and(|(open, _)| open == name) {
            self.open = None;
        }
        if self.renaming.as_deref() == Some(name) {
            self.renaming = None;
            self.rename_note = None;
        }
        // What was being typed for its Manager work, and the number of workers it had before it was taken back, go with it.
        if self.allowing.as_deref() == Some(name) {
            self.allowing = None;
            self.allow_note = None;
        }
        if self.allow_last.as_ref().is_some_and(|(who, _)| who == name) {
            self.allow_last = None;
        }
        self.work_before.remove(name);
        self.let_go_far(name);
        self.let_go_moving(name);
    }

    /// Whether something runs under a computer that is not done: an update that is on its way, or a file that is being asked about, answered or sent. What comes back from it
    /// comes back to the name it was started under, so a computer that is busy keeps its name until it is done.
    pub(super) fn is_busy(&self, name: &str) -> bool {
        self.updates.get(name).is_some_and(Updating::is_busy)
            || matches!(&self.moving, Some(Moving::Preparing { machine, .. } | Moving::Confirming { machine, .. } | Moving::Underway { machine, .. }) if machine == name)
    }

    /// The number of the file that the sheet is about to ask about.
    pub(super) fn next_move(&mut self) -> u64 {
        self.moves += 1;
        self.moves
    }

    /// `name` is not on the list any more: what is on its way to it is told to stop, and the sheet lets its file go whole, so that what the far end or the job says later is for no sheet and a file may
    /// be asked about for another computer.
    pub(super) fn let_go_moving(&mut self, name: &str) {
        if !self.moving.as_ref().is_some_and(|moving| moving.machine() == name) {
            return;
        }
        if let Some(Moving::Underway { cancel, .. }) = &self.moving {
            cancel.store(true, Ordering::SeqCst);
        }
        self.moving = None;
    }

    /// `name` is not on the list any more, or is reached another way: the connection that asked it about folders, the home that it said and the folder that it listed are of the computer that was there. They are let go,
    /// so that the computer that stands under the name next is asked for itself and the sheet does not offer it the files of the other.
    pub(super) fn let_go_far(&mut self, name: &str) {
        if self.far.as_ref().is_some_and(|(far, _)| far == name) {
            self.far = None;
        }
        if self.listing.as_ref().is_some_and(|listing| listing.machine == name) {
            self.listing = None;
        }
        self.home.remove(name);
    }

    /// A load question is asked of the Computer: its number, which its answer has to bring to be taken.
    fn meter_asked(&mut self, name: &str) -> u64 {
        self.meters_asked += 1;
        self.meters_in_flight.insert(name.to_string(), self.meters_asked);
        self.meters_asked
    }

    /// `name` is not on the list any more, or is reached another way: what was read of its load, the question that is on its way to it and the connection that was made for it are of the computer that was there. They are
    /// let go, so that the computer that stands under the name next is asked for itself and shows nothing of the other, and what the old one says when its answer comes is put on nothing (`SettingsView::metered`).
    pub(super) fn let_go_meters(&mut self, name: &str) {
        self.meters.remove(name);
        self.meters_in_flight.remove(name);
        self.meter_fars.remove(name);
    }

    /// What the far end said of the folder that was asked about (`ask`: the Computer and the folder), through `through`. It is taken only while that connection is the one that the Computer is reached by:
    /// a Computer that was taken off the list, or that is reached another way since, has let it go (`let_go_far`), and what it says now is of a computer that does not stand under the name any more.
    /// Whether it was taken.
    fn listed(&mut self, through: &Arc<Far>, ask: &(String, String), home: Option<String>, items: Option<Vec<(String, bool)>>) -> bool {
        if !self.far.as_ref().is_some_and(|(name, now)| *name == ask.0 && Arc::ptr_eq(now, through)) {
            return false;
        }
        if let Some(home) = home {
            self.home.insert(ask.0.clone(), home);
        }
        if let (Some(listing), Some(items)) = (&mut self.listing, items)
            && listing.machine == ask.0
            && listing.folder == ask.1
        {
            listing.items = items;
        }
        true
    }

    /// `name` is reached another way than it was when its file was asked about (another host, other options of ssh, another command): the computer that was looked at is not the one that is there. A question
    /// that waits, and the far end that is being asked, are refused on the sheet; a file that is on its way is told to stop, and the sheet says what came of it when its job has ended; the words of a file that
    /// has ended are put away.
    pub(super) fn refuse_moving(&mut self, name: &str) {
        let Some(moving) = self.moving.as_ref().filter(|moving| moving.machine() == name) else { return };
        let then = match moving {
            Moving::Underway { cancel, .. } => {
                cancel.store(true, Ordering::SeqCst);
                return;
            }
            Moving::Finished { .. } => None,
            Moving::Preparing { .. } | Moving::Confirming { .. } => Some(Moving::Finished { machine: name.to_string(), words: changed_words(name), failed: true }),
        };
        self.moving = then;
    }

    /// The boxes are filled for another file (a door of a Thread): what waits for a yes, and the words of what has ended, are put away; a file that is being asked about or is on its way is not, it ends on the sheet
    /// and its news is its own.
    fn put_away_moving(&mut self) {
        if !is_live(self.moving.as_ref()) {
            self.moving = None;
        }
    }

    /// A window test that opens the sheet of a computer: the folder that is typed is listed by asking the far end, which a computer that is not there would be dialled for with ssh. This is a far
    /// end that no one answers for, so that nothing is dialled.
    #[cfg(test)]
    pub(super) fn no_far_end(&mut self, name: &str) {
        self.far = Some((name.to_string(), no_far(name)));
    }

    /// The connection that asks `spec` about its folders or its load: a window test dials nothing, also for a connection that is made anew after the old one was let go (`let_go_far`).
    #[cfg(not(test))]
    fn far_to(&self, spec: &MachineConfig) -> Arc<Far> {
        Far::new(spec)
    }

    #[cfg(test)]
    fn far_to(&self, spec: &MachineConfig) -> Arc<Far> {
        match &self.far_for {
            Some(make) => make(spec),
            None => no_far(&spec.name),
        }
    }

    /// The connection that asks `machine` for its load, kept from one question to the next: the far end keeps its previous CPU ticks, to say the CPU over the time between two.
    fn meter_far(&mut self, machine: &MachineConfig) -> Arc<Far> {
        let name = machine.name.trim();
        if let Some(far) = self.meter_fars.get(name) {
            return far.clone();
        }
        let far = self.far_to(machine);
        self.meter_fars.insert(name.to_string(), far.clone());
        far
    }

    /// A window test that answers a check on its own: the computer that answered is asked for its load next, which is a connection of its own, and no test makes one. A computer that is
    /// said to have its question on its way is not asked again.
    #[cfg(test)]
    pub(super) fn meters_not_asked(&mut self, names: &[&str]) {
        self.meters_in_flight.extend(names.iter().map(|name| (name.to_string(), 0)));
    }

    /// A computer that was called `from` is called `to`: what is kept of it (its line pressed open, its readings, what an update said of it) stays with it.
    pub(super) fn renamed(&mut self, from: &str, to: &str) {
        fn moved<V>(map: &mut HashMap<String, V>, from: &str, to: &str) {
            if let Some(kept) = map.remove(from) {
                map.insert(to.to_string(), kept);
            }
        }
        fn moved_in(set: &mut HashSet<String>, from: &str, to: &str) {
            if set.remove(from) {
                set.insert(to.to_string());
            }
        }
        moved(&mut self.updates, from, to);
        moved(&mut self.previous, from, to);
        moved(&mut self.meters, from, to);
        moved(&mut self.home, from, to);
        moved(&mut self.heard, from, to);
        moved(&mut self.wake_failed, from, to);
        self.checks.renamed(from, to);
        // A wake that was sent is of the computer: its row goes on waiting under the new name, and the old name is left with no mark for another host to be given later. What Tailscale said of the host
        // was said for the old name; it is let go and asked again under the new one, if the computer fails again.
        if crate::wake::wake_sent(from) {
            crate::wake::clear_sent(from);
            crate::wake::mark_sent(to);
        }
        crate::tailscale::clear_episode(from);
        moved_in(&mut self.unfolded, from, to);
        moved_in(&mut self.details_open, from, to);
        // A question that is on its way, and the connection that was made for it, are of the name that was asked: its answer is let go of (`SettingsView::metered`), and the next question is asked through a
        // connection that is made again.
        self.meters_in_flight.remove(from);
        self.meter_fars.remove(from);
        if self.over.as_deref() == Some(from) {
            self.over = Some(to.to_string());
        }
        if let Some((open, _)) = self.menu.as_mut()
            && open.as_str() == from
        {
            *open = to.to_string();
        }
        if let Some((open, _)) = self.open.as_mut()
            && open.as_str() == from
        {
            *open = to.to_string();
        }
        if self.far.as_ref().is_some_and(|(name, _)| name == from) {
            self.far = None;
        }
        if let Some(listing) = self.listing.as_mut()
            && listing.machine == from
        {
            listing.machine = to.to_string();
        }
        // What was kept for its Manager work follows it: the entry of the file does (`config_edit::rename`).
        moved(&mut self.work_before, from, to);
        if self.allowing.as_deref() == Some(from) {
            self.allowing = Some(to.to_string());
        }
        if let Some((who, _)) = self.allow_last.as_mut()
            && who.as_str() == from
        {
            *who = to.to_string();
        }
        self.renaming = None;
        self.rename_note = None;
    }
}

/// What the other side of a path that was typed here is: `~` is this Mac's home.
fn local_path(typed: &str) -> std::path::PathBuf {
    let typed = typed.trim();
    match (crate::os_paths::tilde_below(typed), crate::procinfo::home()) {
        (Some(rest), Some(home)) => crate::os_paths::below(&home, rest),
        (None, Some(home)) if typed == "~" => home,
        _ => std::path::PathBuf::from(typed),
    }
}

impl SettingsView {
    // ---- load meters (this Mac and reached computers) ----------------------------------------------------------

    /// Starts or stops the 5-second load polling loop according to whether `Page::Computers` is open.
    pub(super) fn sync_meters_polling(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Computers {
            self.computers.meters_polling = None;
            self.computers.menu = None;
            // What the agent said is stale by the next opening: it is asked again then.
            self.computers.agent.forget_answer();
            return;
        }
        #[cfg(feature = "offscreen")]
        let interval = std::env::var("CURSIO_METERS_INTERVAL_MS")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|ms| *ms >= 50)
            .map(Duration::from_millis)
            .unwrap_or(METERS_INTERVAL);
        #[cfg(not(feature = "offscreen"))]
        let interval = METERS_INTERVAL;

        self.poll_meters_once(cx);
        self.ask_the_agent_once(cx);
        if self.computers.meters_polling.is_none() {
            self.computers.meters_polling = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(interval).await;
                    let keep_going = this.update(cx, |this, cx| {
                        if this.page != Page::Computers {
                            this.computers.meters_polling = None;
                            return false;
                        }
                        this.poll_meters_once(cx);
                        true
                    });
                    if !keep_going.unwrap_or(false) {
                        break;
                    }
                }
            }));
        }
    }

    /// Polls this Mac in-process and each reached computer via `Question::Load` off the window thread.
    /// Never asks when the page is closed or a computer is not reached, and never queues a second question while one is in flight.
    pub(super) fn poll_meters_once(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Computers {
            return;
        }
        if !self.computers.meters_in_flight.contains_key(THIS_MAC_KEY) {
            self.computers.meters_in_flight.insert(THIS_MAC_KEY.to_string(), 0);
            let sampler = self.computers.local_sampler.clone();
            cx.spawn(async move |this, cx| {
                let reading = cx
                    .background_executor()
                    .spawn(async move {
                        sampler
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .sample()
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.computers.meters_in_flight.remove(THIS_MAC_KEY);
                    if let Some(reading) = reading {
                        this.computers.meters.entry(THIS_MAC_KEY.to_string()).or_default().push(reading);
                        cx.notify();
                    }
                });
            })
            .detach();
        }

        let machines: Vec<MachineConfig> = self.config.machines.clone();
        for machine in machines {
            let name = machine.name.trim().to_string();
            let reached = matches!(self.standing.get(&name), Some(Standing::Reached(_)));
            if !reached {
                if matches!(self.standing.get(&name), Some(Standing::Failed(why)) if !remote::is_missing(why)) {
                    self.computers.meters.entry(name).or_default().mark_offline();
                }
                continue;
            }
            if self.computers.meters_in_flight.contains_key(&name) {
                continue;
            }
            let ticket = self.computers.meter_asked(&name);
            let far = self.computers.meter_far(&machine);
            let (asked_name, asked_through) = (name.clone(), far.clone());
            cx.spawn(async move |this, cx| {
                let outcome = cx
                    .background_executor()
                    .spawn(async move { far.ask_within(Question::Load, Duration::from_secs(10)) })
                    .await;
                let _ = this.update(cx, |this, cx| this.metered(&asked_name, ticket, &asked_through, outcome, cx));
            })
            .detach();
        }
    }

    /// What the far end of `name` said to the load question numbered `ticket`, asked through `through`. It is taken only while that question is the one that stands for the Computer: one that was taken off the list,
    /// reached another way or called by another name since has let it go (`Extras::let_go_meters`, `Extras::renamed`), and what the far end says then is of a computer that does not stand under the name any more.
    /// An answer that comes late does not end the question of the Computer that has the name now, does not take its connection and does not mark it offline.
    fn metered(&mut self, name: &str, ticket: u64, through: &Arc<Far>, outcome: Result<crate::far::Told, String>, cx: &mut Context<Self>) {
        if self.computers.meters_in_flight.get(name) != Some(&ticket) {
            return;
        }
        self.computers.meters_in_flight.remove(name);
        if self.machine_named(name).is_none() {
            return;
        }
        let now = self.meters_now();
        let ring = self.computers.meters.entry(name.to_string()).or_default();
        match outcome {
            Ok(told) => {
                if let Some(reading) = told.load {
                    ring.push_heard(reading, now);
                } else if let Some(err) = told.error.as_deref()
                    && crate::far::is_older(err)
                {
                    ring.mark_update();
                }
            }
            Err(why) => {
                if crate::far::is_older(&why) {
                    ring.mark_update();
                } else {
                    ring.mark_offline();
                    // The connection that failed is let go, and the next question makes another.
                    if self.computers.meter_fars.get(name).is_some_and(|kept| Arc::ptr_eq(kept, through)) {
                        self.computers.meter_fars.remove(name);
                    }
                }
            }
        }
        cx.notify();
    }

    fn meters_now(&self) -> i64 {
        self.computers.meters_clock.unwrap_or_else(loadmeter::now_unix)
    }

    fn meter_state_of(&self, key: &str) -> MeterState {
        let now = self.meters_now();
        if key != THIS_MAC_KEY {
            match self.standing.get(key) {
                Some(Standing::Failed(why)) if !remote::is_missing(why) => return MeterState::Offline,
                Some(Standing::Reached(_)) if self.builds.get(key) == Some(&remote::Build::Older) => {
                    return MeterState::Update;
                }
                _ => {}
            }
        }
        self.computers
            .meters
            .get(key)
            .map(|ring| ring.state_at(now))
            .unwrap_or(MeterState::Waiting)
    }

    // ---- put this Cursio there, or go back ---------------------------------------------------------------------

    /// Update Cursio (and Roll back): the build that is run there is changed to this one (or to the one before), and the
    /// next connection uses it. What runs there now is not ended: the settings say so, and offer to reconnect.
    pub(super) fn update_machine(&mut self, name: &str, back: bool, cx: &mut Context<Self>) {
        if self.computers.updates.get(name).is_some_and(Updating::is_busy) || self.asking(name) {
            return;
        }
        let Some(machine) = self.machine_named(name) else { return };
        let name = name.to_string();
        // How it goes, and the offers to reconnect or go back, are under the line: it is pressed open for them.
        self.computers.unfolded.insert(name.clone());
        if let Some(command) = remote_update::runs_own_program(&machine) {
            let said = tr_f!(
                "{name} runs Cursio from {command}, as its entry in the file says: a build put in ~/.cursio/bin would never be \
                 used there. Take `command` out of the entry, or bring that program up to date yourself.", name = name, command = command
            );
            self.computers.updates.insert(name, Updating::Failed(said));
            cx.notify();
            return;
        }
        let first = if back { tr!("Going back\u{2026}").to_string() } else { remote_update::Step::Asking.words() };
        let ticket = self.begin_update(&machine, first);
        let host = machine.host.clone();
        cx.notify();
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<Progress>();
        cx.background_executor()
            .spawn(async move {
                let ssh = remote::over(&machine);
                let job = remote_update::Job { ssh: &ssh, host: &machine.host, dir: remote_update::home_dir_of(&machine) };
                let steps = tx.clone();
                let mut tell = move |step| {
                    let _ = steps.unbounded_send(Progress::Step(step));
                };
                let done = if back {
                    remote_update::roll_back(&job, &mut tell)
                } else {
                    match std::env::current_exe() {
                        Ok(exe) => {
                            let helpers = remote::helper_dirs(&exe);
                            remote_update::update(&job, &remote_update::Platform::own(), &exe, &helpers, crate::BUILD, &mut tell)
                        }
                        Err(error) => Err(tr_f!("cannot tell where this program is: {}", crate::io_words::why(&error))),
                    }
                };
                let _ = tx.unbounded_send(Progress::Done(done));
            })
            .detach();
        cx.spawn(async move |this, cx| {
            while let Some(progress) = rx.next().await {
                let last = matches!(progress, Progress::Done(_));
                if this.update(cx, |this, cx| this.updated(ticket, progress, cx)).is_err() || last {
                    return;
                }
            }
            // The sender disappeared before Done. Retire only this ticket,
            // even if the same name was reused while the job was away.
            let failed = Progress::Done(Err(remote_update::unverified(&host)));
            let _ = this.update(cx, |this, cx| this.updated(ticket, failed, cx));
        })
        .detach();
    }

    /// Cursio on `machine` is being brought up to date, or taken back a build: its line says `first`, and the errand has the number that what the update says on the way is brought back with (`updated`).
    fn begin_update(&mut self, machine: &MachineConfig, first: String) -> u64 {
        let name = machine.name.trim().to_string();
        let ticket = self.computers.checks.begin(Errand::Update, &name, Target::of(machine), None);
        self.computers.updates.insert(name, Updating::Busy(first));
        ticket
    }

    /// What the update of the errand `ticket` says: a step on the way, or how it ended. It is of the computer that the update was sent to, as the list holds it now, and of no other that has its name:
    /// a computer that was taken off the list or pointed at another host while it was updated has nothing of it, is not offered a reconnect, is not asked again for it and does not take the build
    /// that going back would run from it (`still_there`).
    fn updated(&mut self, ticket: u64, progress: Progress, cx: &mut Context<Self>) {
        let last = matches!(progress, Progress::Done(_));
        let Some((name, asked)) = self.computers.checks.find(ticket) else { return };
        if last {
            self.computers.checks.end(ticket);
        }
        let Some(machine) = still_there(&name, &asked, &self.config.machines) else { return };
        match progress {
            Progress::Step(step) => {
                self.computers.updates.insert(name, Updating::Busy(step.words()));
            }
            Progress::Done(Ok(outcome)) => {
                match &outcome.previous {
                    Some(build) => self.computers.previous.insert(name.clone(), build.clone()),
                    None => self.computers.previous.remove(&name),
                };
                let words = outcome.words(&name);
                self.computers.updates.insert(name, Updating::Done { words, reconnect: !outcome.nothing });
                // Which build is there now is asked again, and the line that says it is as it should be.
                self.reach(machine, None, cx);
            }
            Progress::Done(Err(why)) => {
                self.computers.updates.insert(name, Updating::Failed(why));
            }
        }
        cx.notify();
    }

    /// `Wake`: the packet is sent, and only then the row says that it was (and the computer is asked again as it comes up). A packet that could not leave this Mac (no network, an
    /// address that is no hardware address) says why instead, claims no wake, asks nothing, and leaves `Wake` to press again.
    pub(super) fn wake_machine(&mut self, name: &str, info: &crate::wake::WakeInfo, cx: &mut Context<Self>) {
        match crate::wake::wake(&info.mac, &info.broadcast) {
            Ok(()) => {
                self.computers.wake_failed.remove(name);
                crate::wake::mark_sent(name);
                self.try_machine(name, cx);
                cx.emit(SettingsEvent::ReconnectMachine(name.to_string()));
            }
            Err(error) => {
                self.computers.wake_failed.insert(name.to_string(), crate::io_words::why(&error));
            }
        }
        cx.notify();
    }

    /// `Reconnect now`: the press is taken at once (the chip goes, and the row says that the connection is being made again), the window is asked, and the row ends with what the window
    /// answers or, when it answers nothing, with its own sentence after `RECONNECT_WITHIN`. It never stands as it was, with the same press offered over what that press did.
    fn reconnect_now(&mut self, name: &str, cx: &mut Context<Self>) {
        let attempt = self.begin_reconnect(name);
        cx.emit(SettingsEvent::ReconnectMachine(name.to_string()));
        cx.notify();
        let name = name.to_string();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RECONNECT_WITHIN).await;
            let _ = this.update(cx, |this, cx| this.reconnect_ended(&name, Some(attempt), None, Reconnect::TookLong, cx));
        })
        .detach();
    }

    /// A press of `Reconnect now` is taken: the row waits for the window to say how it went. The press has the number of an errand, and keeps the host that it asked (the computer as the list holds it now), so
    /// that what the window tells of a computer that had the name before, taken off the list and given to another host, is no end of it (`computer_reconnected`). A name that the list does not hold has no
    /// host to keep (a stand-in of the shell's tests), and its press takes the end that is told of the name.
    fn begin_reconnect(&mut self, name: &str) -> u64 {
        let attempt = match self.machine_named(name) {
            Some(machine) => self.computers.checks.begin(Errand::Reconnect, name, Target::of(&machine), None),
            None => self.computers.checks.number(),
        };
        self.computers.updates.insert(name.to_string(), Updating::Reconnecting(attempt));
        attempt
    }

    /// The window tells how the connection to a computer that was asked for again ended. Said of a connection that nobody asked the settings for, it changes nothing here. `of` is where that connection
    /// went, as the window held it: the end is the end of the press only when the press asked that host, so that what a computer that had the name before says, one that was taken off the list and given to
    /// another host, ends nothing of the press on the one that has the name now. None where the window has no computer to name (nothing was open under the name): the name is all there is.
    pub(crate) fn computer_reconnected(&mut self, name: &str, of: Option<&MachineConfig>, end: Reconnect, cx: &mut Context<Self>) {
        self.reconnect_ended(name, None, of.map(Target::of), end, cx);
    }

    fn reconnect_ended(&mut self, name: &str, attempt: Option<u64>, of: Option<Target>, end: Reconnect, cx: &mut Context<Self>) {
        if !ends_the_press(self.computers.checks.asked(Errand::Reconnect, name), of.as_ref()) {
            return;
        }
        let Some(next) = after_reconnect(self.computers.updates.get(name), attempt, name, end) else { return };
        // The press has its end, and keeps nothing of the host that it asked.
        if let Some(&Updating::Reconnecting(press)) = self.computers.updates.get(name) {
            self.computers.checks.end(press);
        }
        self.computers.updates.insert(name.to_string(), next);
        cx.notify();
    }

    /// An update that ended in a way that leaves what is open there on the build before: the row offers `Reconnect now`, as it does after the real thing (which needs a computer to reach).
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn update_ended_offering_reconnect(&mut self, name: &str, cx: &mut Context<Self>) {
        self.computers.unfolded.insert(name.to_string());
        self.computers.updates.insert(name.to_string(), Updating::Done { words: "Put a build there.".to_string(), reconnect: true });
        cx.notify();
    }

    /// The row of a computer stands as it does the moment after `Reconnect now` was pressed, for a test of the shell that must not start a connection.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn wait_for_reconnect(&mut self, name: &str, cx: &mut Context<Self>) {
        self.begin_reconnect(name);
        cx.notify();
    }

    /// Whether the row of a computer still waits for a `Reconnect now` to end.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn waits_for_reconnect(&self, name: &str) -> bool {
        matches!(self.computers.updates.get(name), Some(Updating::Reconnecting(_)))
    }

    // ---- the ports ---------------------------------------------------------------------------------------------

    /// Forward: the ports that were typed are checked, and written in the file as a forward of the computer.
    fn add_forward(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (local, remote_text, label) = (
            self.computers.port_here.read(cx).text().trim().to_string(),
            self.computers.port_there.read(cx).text().trim().to_string(),
            self.computers.port_label.read(cx).text().trim().to_string(),
        );
        let typed = if remote_text.is_empty() { local.clone() } else { format!("{local}:{remote_text}") };
        let outcome = forward::parse_ports(&typed).and_then(|(local, remote)| {
            if let Some(other) = self.config.forwards.iter().find(|one| one.local == local) {
                return Err(tr_f!("Port {local} here is forwarded already, for {}.", other.machine, local = local));
            }
            forward::local_free(local)?;
            Ok((local, remote))
        });
        match outcome {
            Ok((local, remote)) => {
                self.computers.port_note = None;
                let label = forward_label(&label);
                for field in [&self.computers.port_here, &self.computers.port_there, &self.computers.port_label] {
                    field.update(cx, |field, cx| field.clear(window, cx));
                }
                self.pick(Pick::AddForward { machine: name.to_string(), local, remote, label }, cx);
            }
            Err(why) => self.computers.port_note = Some(why),
        }
        cx.notify();
    }

    // ---- the files ---------------------------------------------------------------------------------------------

    /// Send or Fetch: the far end is asked what is at the place, then whatever needs a yes is asked, then it moves.
    fn start_moving(&mut self, name: &str, direction: transfer::Direction, cx: &mut Context<Self>) {
        if is_live(self.computers.moving.as_ref()) {
            return;
        }
        let Some(machine) = self.machine_named(name) else { return };
        let name = name.to_string();
        let op = self.computers.next_move();
        let target = transfer::target_of(&machine);
        let here = self.computers.path_here.read(cx).text().trim().to_string();
        let there = self.computers.path_there.read(cx).text().trim().to_string();
        self.computers.moving = Some(Moving::Preparing { machine: name.clone(), op });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let planned = cx
                .background_executor()
                .spawn(async move {
                    let ssh = remote::over(&machine);
                    match direction {
                        transfer::Direction::Send => {
                            if here.is_empty() {
                                return Err(tr_f!("Say which file of {} to send.", crate::this_computer::in_a_sentence()));
                            }
                            transfer::prepare_send(&ssh, &machine.host, &local_path(&here), &there)
                        }
                        transfer::Direction::Fetch => {
                            let folder = if here.is_empty() {
                                crate::procinfo::home().map(|home| home.join("Downloads")).unwrap_or_default()
                            } else {
                                local_path(&here)
                            };
                            transfer::prepare_fetch(&ssh, &machine.host, &there, &folder)
                        }
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| this.planned(op, &name, planned.map(|plan| plan.for_target(target)), cx));
        })
        .detach();
    }

    /// The far end said what is at the place for the file numbered `op`: a question to say yes to, the move itself, or why it cannot be. Only the file that the sheet is asking about takes the answer: one that
    /// was refused, put away or let go since (its computer was edited or taken off the list), or asked about again, is not told anything by it.
    fn planned(&mut self, op: u64, name: &str, planned: Result<transfer::Plan, String>, cx: &mut Context<Self>) {
        if !matches!(&self.computers.moving, Some(Moving::Preparing { op: asking, .. }) if *asking == op) {
            return;
        }
        match planned {
            Ok(plan) if plan.confirm.is_empty() => self.begin_moving(op, name, plan, cx),
            Ok(plan) => {
                self.computers.moving = Some(Moving::Confirming { machine: name.to_string(), plan, op });
                cx.notify();
            }
            Err(why) => {
                self.computers.moving = Some(Moving::Finished { machine: name.to_string(), words: why, failed: true });
                cx.notify();
            }
        }
    }

    /// The file numbered `op` moves, with the count of what has gone shown, and a way to end it.
    fn begin_moving(&mut self, op: u64, name: &str, plan: transfer::Plan, cx: &mut Context<Self>) {
        let name = name.to_string();
        let Some(machine) = self.machine_named(&name) else {
            // The computer is not on the list: nothing is moved, and a sheet that was asking about this file does not stay asking.
            if matches!(&self.computers.moving, Some(Moving::Preparing { op: asking, .. }) if *asking == op) {
                self.computers.moving = None;
                cx.notify();
            }
            return;
        };
        // The plan is for the computer that was asked: one that was edited since (another host, another way in) is not the one that the person looked at, whatever its name.
        if plan.target != transfer::target_of(&machine) {
            self.computers.moving = Some(Moving::Finished { words: changed_words(&name), machine: name, failed: true });
            cx.notify();
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.computers.moving = Some(Moving::Underway { machine: name.clone(), plan: plan.clone(), done: 0, cancel: cancel.clone(), op });
        cx.notify();
        let (tx, rx) = futures::channel::mpsc::unbounded::<News>();
        let job = plan.clone();
        let host = machine.host.clone();
        cx.background_executor()
            .spawn(async move {
                let ssh = remote::over(&machine);
                let counted = tx.clone();
                let mut tell = move |bytes| {
                    let _ = counted.unbounded_send(Ok(bytes));
                };
                let done = match job.direction {
                    transfer::Direction::Send => transfer::send(&ssh, &machine.host, &job, &cancel, &mut tell),
                    transfer::Direction::Fetch => transfer::fetch(&ssh, &machine.host, &job, &cancel, &mut tell),
                };
                let _ = tx.unbounded_send(Err(done));
            })
            .detach();
        Self::follow_job(rx, op, name, host, plan, cx);
    }

    /// The sheet listens to the job of the file numbered `op` until it has said how it ended, and gives each word to `moved`. A channel that closes before that end is a job that is gone (it died, or its task was
    /// let go): the file is told as cut off (`cut_off`) and not waited for, so that the sheet does not say for ever that it is on its way. `host` is as `moved` has it.
    fn follow_job(mut rx: futures::channel::mpsc::UnboundedReceiver<News>, op: u64, name: String, host: String, plan: transfer::Plan, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            while let Some(news) = rx.next().await {
                let last = news.is_err();
                if this.update(cx, |this, cx| this.moved(op, &name, &host, &plan, news, cx)).is_err() || last {
                    return;
                }
            }
            let _ = this.update(cx, |this, cx| this.cut_off(op, &name, &host, &plan, cx));
        })
        .detach();
    }

    /// The channel of the file numbered `op` closed with no end said. The file is not left on its way for ever, and it is not tried again by itself: the sheet says that it was cut off, tells whatever may still run for it to
    /// stop, and keeps what the person has in front of them (the two boxes, the Computer that is open, and which Computer the file was for). What the far end holds is not known, so the way on is a press of `Send file` or
    /// `Fetch file`, which asks it afresh, for the Computer as it is reached then and with a number of its own. Only the file that is on its way takes this: a cut that is told after the file ended, was let go or gave way to
    /// another is no word about the file that stands here, and tells nothing and stops nothing of it.
    fn cut_off(&mut self, op: u64, name: &str, host: &str, plan: &transfer::Plan, cx: &mut Context<Self>) {
        match &self.computers.moving {
            Some(Moving::Underway { op: going, cancel, .. }) if *going == op => cancel.store(true, Ordering::SeqCst),
            _ => return,
        }
        // Named as `moved` names it: by its name while the name is reached as it was when the far end was asked, and by the host that was asked when the name means another host now.
        let as_asked = self.machine_named(name).is_some_and(|now| transfer::target_of(&now) == plan.target);
        let computer = remote::one_line(if as_asked { name } else { host });
        // One whole sentence for each way, as the end of a file that went has.
        let words = match plan.direction {
            transfer::Direction::Send => tr_f!(
                "Sending {file} to {computer} was cut off before it ended, and Cursio was not told how. It is not sent again by itself: press Send file to see what is there now.",
                file = base_name(&plan.from),
                computer = computer
            ),
            transfer::Direction::Fetch => tr_f!(
                "Fetching {file} from {computer} was cut off before it ended, and Cursio was not told how. It is not fetched again by itself: press Fetch file to see what is there now.",
                file = base_name(&plan.from),
                computer = computer
            ),
        };
        self.computers.moving = Some(Moving::Finished { machine: name.to_string(), words, failed: true });
        cx.notify();
    }

    /// What the job of the file numbered `op` says: how much has gone, or how it ended. Only the file that is on its way takes its news: a job that was let go (its computer was edited or taken off the list, the sheet
    /// was put away) may still say how it ended, and that is no word about the file that stands here now. `host` is the one that the file was sent to or fetched from, as it was written when the far end was asked.
    fn moved(&mut self, op: u64, name: &str, host: &str, plan: &transfer::Plan, news: Result<u64, Result<(), transfer::Failure>>, cx: &mut Context<Self>) {
        if !matches!(&self.computers.moving, Some(Moving::Underway { op: going, .. }) if *going == op) {
            return;
        }
        match news {
            Ok(bytes) => {
                if let Some(Moving::Underway { done, .. }) = &mut self.computers.moving {
                    *done = bytes;
                }
            }
            Err(outcome) => {
                let (words, failed) = match outcome {
                    Ok(()) => {
                        // One whole sentence for each way, with the file, its size and where it went as holes: the verb is not a word to put into a sentence of another shape.
                        let (from, size) = (base_name(&plan.from), crate::figures::size_words(plan.size));
                        // The Computer is named while it is reached the way it was when the far end was asked. One that was edited since was told to stop, and a file that had all gone could not be stopped: it is at
                        // the host that was asked (or came from it), and a name that means another host now would say that it is there (or came from there).
                        let as_asked = self.machine_named(name).is_some_and(|now| transfer::target_of(&now) == plan.target);
                        let said = match plan.direction {
                            transfer::Direction::Send => {
                                let went = if as_asked { name } else { host };
                                tr_f!("Sent {} ({}) to {to}.", from, size, to = format!("{went}:{}", plan.to))
                            }
                            transfer::Direction::Fetch if as_asked => tr_f!("Fetched {} ({}) to {to}.", from, size, to = plan.to),
                            transfer::Direction::Fetch => tr_f!("Fetched {} ({}) from {at} to {to}.", from, size, at = format!("{host}:{}", plan.from), to = plan.to),
                        };
                        (said, false)
                    }
                    Err(failure) => (failure.words(), failure != transfer::Failure::Cancelled),
                };
                self.computers.moving = Some(Moving::Finished { machine: name.to_string(), words, failed });
            }
        }
        cx.notify();
    }

    /// The yes to what was asked before it moves.
    fn confirm_moving(&mut self, cx: &mut Context<Self>) {
        match self.computers.moving.take() {
            Some(Moving::Confirming { machine, plan, op }) => self.begin_moving(op, &machine, plan, cx),
            // A press on a question that was refused or put away since it was drawn: what the sheet says now stays.
            other => self.computers.moving = other,
        }
    }

    /// Cancel: what moves stops and leaves nothing; what waits for a yes, or has ended, is put away.
    fn cancel_moving(&mut self, cx: &mut Context<Self>) {
        let underway = match &self.computers.moving {
            Some(Moving::Underway { cancel, .. }) => Some(cancel.clone()),
            _ => None,
        };
        match underway {
            Some(cancel) => cancel.store(true, Ordering::SeqCst),
            None if matches!(self.computers.moving, Some(Moving::Confirming { .. } | Moving::Finished { .. })) => self.computers.moving = None,
            None => {}
        }
        cx.notify();
    }

    /// What the far disk has in the folder that is being typed, asked when the folder changes.
    fn look_far(&mut self, cx: &mut Context<Self>) {
        let Some((machine, Block::Files)) = self.computers.open.clone() else { return };
        let typed = self.computers.path_there.read(cx).text().to_string();
        let folder = transfer::split_typed(&typed).0.to_string();
        if self.computers.listing.as_ref().is_some_and(|listing| listing.machine == machine && listing.folder == folder) {
            return;
        }
        let Some(spec) = self.machine_named(&machine) else { return };
        let far = match &self.computers.far {
            Some((name, far)) if *name == machine => far.clone(),
            _ => {
                let far = self.computers.far_to(&spec);
                self.computers.far = Some((machine.clone(), far.clone()));
                far
            }
        };
        self.computers.listing = Some(Listing { machine: machine.clone(), folder: folder.clone(), items: Vec::new() });
        let home = self.computers.home.get(&machine).cloned();
        // What it says is taken only while this connection is still the Computer's (`Extras::listed`).
        let asked_through = far.clone();
        cx.spawn(async move |this, cx| {
            let ask = (machine.clone(), folder.clone());
            let (home, told) = cx
                .background_executor()
                .spawn(async move {
                    let home = home.or_else(|| far.ask(Question::Home).ok().and_then(|told| told.home));
                    let told = transfer::folder_to_list(&folder, home.as_deref())
                        .map(|dir| far.ask(Question::List { dir }))
                        .unwrap_or_else(|| Err(tr!("home is not known").to_string()));
                    (home, told)
                })
                .await;
            let items: Option<Vec<(String, bool)>> = told.ok().map(|told| told.items.iter().map(|item| (item.name.clone(), item.dir)).collect());
            let _ = this.update(cx, |this, cx| {
                if this.computers.listed(&asked_through, &ask, home, items) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Types into a field under a computer, as a script does: `port-here`, `port-there`, `port-label`, `path-here`,
    /// `path-there`, `rename` (the box of a computer's new name), `work-folder` (the box that takes a folder for a computer's Manager work), and the two of the form that adds one, `name` and `host`.
    /// `plugin` is the field of the Plugins page that takes a link. What was in it is replaced.
    pub fn type_field(&mut self, which: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let field = match which {
            "port-here" => &self.computers.port_here,
            "port-there" => &self.computers.port_there,
            "port-label" => &self.computers.port_label,
            "path-here" => &self.computers.path_here,
            "path-there" => &self.computers.path_there,
            "rename" => &self.computers.rename,
            "work-folder" => &self.computers.allow,
            "name" => &self.machine_name,
            "host" => &self.machine_host,
            "plugin" => match &self.plugins.install_field {
                Some(field) => field,
                None => return,
            },
            _ => return,
        }
        .clone();
        field.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
    }

    // ---- showing it ---------------------------------------------------------------------------------------------

    /// Opens or closes a block under a computer's row.
    fn toggle_block(&mut self, name: &str, block: Block, window: &mut Window, cx: &mut Context<Self>) {
        if self.computers.open.as_ref().is_some_and(|(open, shown)| open == name && *shown == block) {
            self.computers.open = None;
            cx.notify();
            return;
        }
        self.open_block(name, block, window, cx);
    }

    fn open_block(&mut self, name: &str, block: Block, window: &mut Window, cx: &mut Context<Self>) {
        // The block is under the line of its computer, which is pressed open for it: a palette item or a Download that asks for one
        // must not leave the keyboard in a field that is not drawn.
        self.computers.unfolded.insert(name.to_string());
        self.computers.open = Some((name.to_string(), block));
        self.computers.port_note = None;
        if block == Block::Files {
            let hint = tr_f!("On {name}: where it goes, or the file to fetch", name = name);
            self.computers.path_there.update(cx, |field, cx| field.set_placeholder(hint, window, cx));
            self.look_far(cx);
        }
        // The state of a forward changes by itself: what is open is redrawn now and then, until nothing is open and nothing runs.
        if self.computers.watching.is_none() {
            self.computers.watching = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(std::time::Duration::from_millis(500)).await;
                    let more = this.update(cx, |this, cx| {
                        let more = this.computers.is_changing();
                        if more {
                            cx.notify();
                        } else {
                            // So that the next block that is opened starts it again.
                            this.computers.watching = None;
                        }
                        more
                    });
                    if !more.unwrap_or(false) {
                        break;
                    }
                }
            }));
        }
        cx.notify();
    }

    /// The palette (or a banner) asked for something to be done to a computer.
    pub fn show_computer(&mut self, name: &str, what: Computing, window: &mut Window, cx: &mut Context<Self>) {
        self.show_machines(window, cx);
        let Some(ix) = self.config.machines.iter().position(|machine| machine.name.trim() == name) else { return };
        match what {
            Computing::Update => {
                self.update_machine(name, false, cx);
                // What the update says is on the computer's own line: the page is taken to it, and not to the field that adds a computer.
                self.bring_into_sight(Page::Computers, format!("machine-row-{ix}"));
            }
            Computing::Forward => {
                self.open_block(name, Block::Ports, window, cx);
                let focus = self.computers.port_here.read(cx).focus.clone();
                window.focus(&focus, cx);
                self.bring_into_sight(Page::Computers, "forward-local");
            }
            Computing::Send | Computing::Fetch => {
                self.open_block(name, Block::Files, window, cx);
                let (field, id) = if what == Computing::Send { (&self.computers.path_here, "files-here") } else { (&self.computers.path_there, "files-there") };
                let focus = field.read(cx).focus.clone();
                window.focus(&focus, cx);
                self.bring_into_sight(Page::Computers, id);
            }
            Computing::Download(file) => {
                // The file is where it is on that computer; where it goes here is the person's to say (the Downloads folder when
                // it is left empty), so the keyboard is in that field.
                self.open_block(name, Block::Files, window, cx);
                self.computers.put_away_moving();
                self.computers.path_here.update(cx, |field, cx| field.clear(window, cx));
                self.computers.path_there.update(cx, |field, cx| field.preset(&file, window, cx));
                let focus = self.computers.path_here.read(cx).focus.clone();
                window.focus(&focus, cx);
                self.bring_into_sight(Page::Computers, "files-here");
                cx.notify();
            }
            Computing::Upload { file, folder } => {
                // Both are where the person put them: the file that was picked, and the folder that the file goes into there (with the slash that says it is a folder). Nothing is sent here:
                // the person looks at what is in the form and presses `Send file`, as for any file, and that asks before it replaces anything.
                self.open_block(name, Block::Files, window, cx);
                self.computers.put_away_moving();
                self.computers.path_here.update(cx, |field, cx| field.preset(&file, window, cx));
                let folder = format!("{}/", folder.trim_end_matches('/'));
                self.computers.path_there.update(cx, |field, cx| field.preset(&folder, window, cx));
                let focus = self.computers.path_here.read(cx).focus.clone();
                window.focus(&focus, cx);
                self.bring_into_sight(Page::Computers, "files-here");
                cx.notify();
            }
            Computing::Show => {
                // Its line is pressed open and the page is taken to it, and not to the field that adds a computer.
                self.computers.unfolded.insert(name.to_string());
                self.bring_into_sight(Page::Computers, format!("machine-row-{ix}"));
                cx.notify();
            }
        }
    }

    /// Keys of the fields under a computer: Return does what the form is for, Tab goes to the next field, Escape empties
    /// the field before it closes anything. False when the key is not one of those, or the keyboard is elsewhere.
    pub(super) fn computers_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if event.keystroke.key.as_str() == "escape" && self.computers.menu.take().is_some() {
            cx.notify();
            return true;
        }
        // The box that a computer is renamed in: Return takes the name, Escape leaves it as it was.
        if self.computers.renaming.is_some() && self.computers.rename.read(cx).focus.is_focused(window) {
            match event.keystroke.key.as_str() {
                "enter" => {
                    self.rename_machine(window, cx);
                    return true;
                }
                "escape" => {
                    self.stop_renaming(window, cx);
                    return true;
                }
                _ => return false,
            }
        }
        // The box that takes a folder for the Manager work of a computer: Return takes it, Escape puts the box away and writes nothing.
        if self.computers.allowing.is_some() && self.computers.allow.read(cx).focus.is_focused(window) {
            match event.keystroke.key.as_str() {
                "enter" => {
                    self.work_folder_add(window, cx);
                    return true;
                }
                "escape" => {
                    self.work_form_close(window, cx);
                    return true;
                }
                _ => return false,
            }
        }
        if self.ssh_fields_key(event, window, cx) || self.computers_filter_key(event, window, cx) {
            return true;
        }
        let Some((name, block)) = self.computers.open.clone() else { return false };
        let fields: Vec<Entity<Field>> = self.computers.fields(block).into_iter().cloned().collect();
        let Some(at) = fields.iter().position(|field| field.read(cx).focus.is_focused(window)) else { return false };
        match event.keystroke.key.as_str() {
            "escape" if !fields[at].read(cx).text().is_empty() => {
                self.computers.port_note = None;
                fields[at].update(cx, |field, cx| field.erase(window, cx));
                true
            }
            "enter" if block == Block::Ports => {
                self.add_forward(&name, window, cx);
                true
            }
            "enter" => {
                // From where it is on this Mac to where it goes there, and from there it is done: a file that is
                // here is sent, and anything else is a folder to fetch into.
                if at == 0 && self.computers.path_there.read(cx).text().trim().is_empty() {
                    let focus = fields[1].read(cx).focus.clone();
                    window.focus(&focus, cx);
                } else {
                    let here = local_path(self.computers.path_here.read(cx).text());
                    let direction = if super::typed_paths::file_is_there(&here) { transfer::Direction::Send } else { transfer::Direction::Fetch };
                    self.start_moving(&name, direction, cx);
                }
                true
            }
            "tab" => {
                // At the path there, Tab goes as far as the offers agree; when that adds nothing it moves on, as it does
                // in the other fields.
                if !event.keystroke.modifiers.shift && block == Block::Files && at == 1 {
                    let typed = fields[1].read(cx).text().to_string();
                    if let Some(longer) = transfer::common(&self.offers(&name, cx)).filter(|longer| longer.len() > typed.len()) {
                        fields[1].update(cx, |field, cx| field.preset(&longer, window, cx));
                        self.look_far(cx);
                        return true;
                    }
                }
                let next = if event.keystroke.modifiers.shift { (at + fields.len() - 1) % fields.len() } else { (at + 1) % fields.len() };
                let focus = fields[next].read(cx).focus.clone();
                window.focus(&focus, cx);
                true
            }
            _ => false,
        }
    }

    // ---- what is drawn -----------------------------------------------------------------------------------------

    /// What goes under a computer's row besides what it says of itself: the update status and the block that is open.
    pub(super) fn computers_under(&self, name: &str, ix: usize, window: &Window, cx: &mut Context<Self>) -> Div {
        let shown = self.computers.open.as_ref().filter(|(open, _)| open == name).map(|(_, block)| *block);
        let update_row = self.update_status_row(name, ix, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .when_some(update_row, |column, row| column.child(row))
            .when(shown == Some(Block::Ports), |column| column.child(self.ports_block(name, ix, window, cx)))
            .when(shown == Some(Block::Files), |column| column.child(self.files_block(name, ix, window, cx)))
    }

    /// How an update of Cursio on a computer stands, and the buttons to reconnect or roll back when an update was run.
    fn update_status_row(&self, name: &str, ix: usize, cx: &mut Context<Self>) -> Option<Div> {
        let theme = self.theme;
        let (words, color, reconnect) = match self.computers.updates.get(name)? {
            Updating::Busy(words) => (words.clone(), theme.text_dim, false),
            Updating::Done { words, reconnect } => (words.clone(), theme.text_dim, *reconnect),
            Updating::Failed(why) => (why.clone(), theme.danger, false),
            Updating::Reconnecting(_) => (tr_f!("Reconnecting to {name}\u{2026}", name = remote::one_line(name)), theme.text_dim, false),
        };
        let busy = self.computers.updates.get(name).is_some_and(Updating::is_busy);
        let (reconnect_name, back_name) = (name.to_string(), name.to_string());
        let runs_own_program = self
            .machine_named(name)
            .is_some_and(|machine| machine.command.as_deref().is_some_and(|command| !command.trim().is_empty()));
        let rollback = self.computers.previous.get(name).cloned().filter(|_| !runs_own_program);
        let lines: Vec<String> = words.lines().map(str::to_string).collect();
        let has_buttons = reconnect || rollback.is_some();
        Some(
            div()
                .pl(px(18.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .when(!lines.is_empty(), |column| {
                    column.child(
                        div()
                            .flex()
                            .flex_col()
                            .text_size(px(12.0))
                            .line_height(px(17.0))
                            .text_color(color)
                            .children(lines.into_iter().map(|line| div().child(SharedString::from(line)))),
                    )
                })
                .when(has_buttons, |column| {
                    column.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(controls::SM))
                            .when(reconnect, |row| {
                                row.child(named(
                                    widgets::chip(("reconnect-machine", ix), tr!("Reconnect now"), true, theme)
                                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.reconnect_now(&reconnect_name, cx))),
                                    move || format!("reconnect-machine-{ix}"),
                                ))
                            })
                            .when_some(rollback, |row, build| {
                                row.child(named(
                                    widgets::chip(("rollback-machine", ix), SharedString::from(tr_f!("Roll back to {build}", build = build)), false, theme)
                                        .disabled(busy)
                                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                            this.update_machine(&back_name, true, cx)
                                        })),
                                    move || format!("rollback-machine-{ix}"),
                                ))
                            }),
                    )
                }),
        )
    }

    /// The floating menu of a reached computer: Check, Watch, Agents, Update Cursio, Ports, and Files.
    fn computer_menu_layer(&self, name: &str, ix: usize, at: gpui_kit::Point<gpui_kit::Pixels>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let shown = self.computers.open.as_ref().filter(|(open, _)| open == name).map(|(_, block)| *block);
        let forwards = self.config.forwards_of(name).len();
        let ports_label = if forwards == 0 { tr!("Ports").to_string() } else { tr_f!("Ports ({forwards})", forwards = forwards) };
        let behind = self.builds.get(name).is_some_and(remote::Build::is_behind);
        let asking = self.asking(name);
        let agents_open = self.agents_there.as_deref() == Some(name);
        let watching = self.machine_named(name).is_some_and(|machine| machine.watch);
        let busy = self.computers.updates.get(name).is_some_and(Updating::is_busy);
        let runs_own_program = self
            .machine_named(name)
            .is_some_and(|machine| machine.command.as_deref().is_some_and(|command| !command.trim().is_empty()));
        let rollback = self.computers.previous.get(name).cloned().filter(|_| !runs_own_program);
        let (can_up, can_down) = (self.computer_can_step(name, true), self.computer_can_step(name, false));
        let (up_name, down_name) = (name.to_string(), name.to_string());
        let (try_name, watch_name, agents_name, update_name, back_name, ports_name, files_name) = (
            name.to_string(),
            name.to_string(),
            name.to_string(),
            name.to_string(),
            name.to_string(),
            name.to_string(),
            name.to_string(),
        );
        let menu_item = |id: (&'static str, usize), probe_id: String, label: SharedString, active: bool, disabled: bool| {
            named(
                div()
                    .id(id)
                    .w_full()
                    .h(px(controls::MENU_ROW))
                    .px(px(controls::SM))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(12.5))
                    .text_color(if disabled { theme.text_faint } else { theme.text })
                    .when(!disabled, |row| {
                        row.cursor_pointer()
                            .lit(&theme, Lit::Menu)
                            .when(active, |row| row.selected_tone(&theme, Tone::Floating))
                    })
                    .child(label),
                move || probe_id.clone(),
            )
        };
        let card = widgets::card_of(theme, design::POP)
            .w(px(236.0))
            .p(px(design::HALF))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(
                menu_item(("try-machine", ix), format!("try-machine-{ix}"), tr!("Check").into(), false, asking).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.computers.menu = None;
                        this.try_machine(&try_name, cx);
                    },
                )),
            )
            .child(
                div()
                    .id(("watch-machine-row", ix))
                    .w_full()
                    .px(px(controls::SM))
                    .py(px(4.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .shaped(Form::Chip)
                    .tooltip(widgets::tip(
                        tr!("Watch this computer"),
                        Some(tr!("Keeps its agents on the rail when no tab is open")),
                        None,
                        theme,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(controls::SM))
                            .child(div().text_size(px(12.5)).text_color(theme.text).child(tr!("Watch")))
                            .child(self.switch_for(
                                ("watch-machine", ix),
                                format!("watch-machine-{ix}"),
                                watching,
                                move |on| Pick::WatchMachine(watch_name.clone(), on),
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(15.0))
                            .text_color(theme.text_dim)
                            .child(tr!("Keeps its agents on the rail when no tab is open")),
                    ),
            )
            .child(
                menu_item(("agents-machine", ix), format!("agents-machine-{ix}"), tr!("Agents").into(), agents_open, false).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.computers.menu = None;
                        this.toggle_agents_there(&agents_name, cx);
                    }),
                ),
            )
            .child(
                menu_item(("update-machine", ix), format!("update-machine-{ix}"), tr!("Update Cursio").into(), behind, asking).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.computers.menu = None;
                        this.update_machine(&update_name, false, cx);
                    }),
                ),
            )
            .when_some(rollback, |col, build| {
                col.child(
                    menu_item(
                        ("rollback-machine-menu", ix),
                        format!("rollback-machine-{ix}"),
                        SharedString::from(tr_f!("Roll back to {build}", build = build)),
                        false,
                        busy,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.computers.menu = None;
                        this.update_machine(&back_name, true, cx);
                    })),
                )
            })
            .child(
                menu_item(
                    ("ports-machine", ix),
                    format!("ports-machine-{ix}"),
                    SharedString::from(ports_label),
                    shown == Some(Block::Ports),
                    false,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.computers.menu = None;
                    this.toggle_block(&ports_name, Block::Ports, window, cx);
                })),
            )
            .child(
                menu_item(("files-machine", ix), format!("files-machine-{ix}"), tr!("Files").into(), shown == Some(Block::Files), false)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.computers.menu = None;
                        this.toggle_block(&files_name, Block::Files, window, cx);
                    })),
            )
            // The order of the list without a hand on a pointer: the same order that a drop on the neighbour makes (`computer_order.rs`).
            .child(
                menu_item(("move-up-machine", ix), format!("move-up-machine-{ix}"), tr!("Move up").into(), false, !can_up)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.computer_step(&up_name, true, cx))),
            )
            .child(
                menu_item(("move-down-machine", ix), format!("move-down-machine-{ix}"), tr!("Move down").into(), false, !can_down)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.computer_step(&down_name, false, cx))),
            );
        gpui_kit::deferred(
            div()
                .id(("computer-menu-scrim", ix))
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.computers.menu = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.computers.menu = None;
                        cx.notify();
                    }),
                )
                .child(
                    gpui_kit::anchored()
                        .position(point(at.x, at.y + px(6.0)))
                        .snap_to_window_with_margin(px(controls::SM))
                        .child(controls::mount(
                            named(card, move || format!("computer-menu-{ix}")),
                            "computer-menu",
                        )),
                ),
        )
        .with_priority(crate::layers::Layer::Menu.level())
        .into_any_element()
    }

    /// The ports of a computer: each forward with how it stands, and a form for another.
    fn ports_block(&self, name: &str, ix: usize, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        // The line that signs in to the Computer by hand, as the strip of its row types it: a forward that gave up for a login that a person has to make has a sign-in beside its row.
        let sign_in_line = self.config.machines.iter().find(|machine| machine.name.trim() == name.trim()).and_then(remote::setup_line);
        let rows: Vec<Div> = self
            .config
            .forwards_of(name)
            .into_iter()
            .map(|one| {
                let (local, remote_port, on) = (one.local, one.remote, one.on);
                let state = if on { forward::state(name, local) } else { None };
                let (word, color, why) = match (&state, on) {
                    (_, false) => (tr!("off").to_string(), theme.text_faint, None),
                    (None, true) if forward::is_closed(name, local) => (tr!("closed, back at the next start").to_string(), theme.text_dim, None),
                    // The sentence over the list says when a forward starts; a word on every row would say it again and cut the port and the label.
                    (None, true) => (String::new(), theme.text_dim, None),
                    (Some(forward::State::Listening), _) => (tr!("listening").to_string(), theme.ok, None),
                    (Some(forward::State::Starting), _) => (tr!("starting\u{2026}").to_string(), theme.text_dim, None),
                    (Some(forward::State::Lost(why)), _) => (tr!("lost, trying again").to_string(), theme.warn, Some(why.clone())),
                    (Some(state), _) => (state.word().to_string(), theme.danger, state.why().map(str::to_string)),
                };
                let label = one.label.clone().filter(|label| !label.is_empty());
                let (forget_name, on_name, retry_name, open_name) = (one.name.clone(), one.name.clone(), name.to_string(), forward::link(local));
                let failed = matches!(state, Some(forward::State::Failed(_)));
                let sign_in = sign_in_line.clone().filter(|_| state.as_ref().is_some_and(forward::State::asks_a_login));
                let sign_in_name = name.to_string();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(controls::HAIR))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(controls::SM))
                            .min_h(px(controls::CONTROL))
                            .child(widgets::dot(color, 7.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .font_family(mono.clone())
                                    .text_size(px(12.0))
                                    .text_color(theme.text)
                                    .child(SharedString::from(format!(
                                        "localhost:{local} \u{2192} {name}:{remote_port}{}",
                                        label.as_ref().map(|label| format!("  {label}")).unwrap_or_default()
                                    ))),
                            )
                            .when(!word.is_empty(), |row| row.child(div().flex_none().text_size(px(12.0)).text_color(color).child(SharedString::from(word))))
                            .when(failed, |row| {
                                row.child(named(
                                    widgets::chip(("forward-retry", local as usize), tr!("Try again"), false, theme).on_click(cx.listener(
                                        move |_, _: &ClickEvent, _, cx| {
                                            forward::retry(&retry_name, local);
                                            cx.notify();
                                        },
                                    )),
                                    move || format!("forward-retry-{local}"),
                                ))
                            })
                            .child(named(
                                widgets::chip(("forward-open", local as usize), tr!("Open"), false, theme)
                                    .disabled(!on)
                                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.open_url(&open_name))),
                                move || format!("forward-open-{local}"),
                            ))
                            .child(self.switch_for(("forward-on", local as usize), format!("forward-on-{local}"), on, move |on| Pick::ForwardOn(on_name.clone(), on), cx))
                            .child(named(
                                controls::icon_button(("forward-forget", local as usize), assets::CLOSE, theme).on(Tone::Card).on_click(cx.listener(
                                    move |this, _: &ClickEvent, _, cx| this.pick(Pick::ForgetForward(forget_name.clone()), cx),
                                )),
                                move || format!("forward-forget-{local}"),
                            )),
                    )
                    // The line is TYPED into a new tab and not run, as the strip of the Computer's row types it: the Return is the person's, and the end of its command asks THIS forward to try again and
                    // nothing else (`SettingsEvent::SetUpForward`).
                    .when_some(sign_in, |column, line| {
                        column.child(div().flex().pl(px(15.0)).child(named(
                            widgets::chip(("forward-set-up", local as usize), tr!("Set up in a Terminal tab"), false, theme)
                                .tooltip(tr!("Types the ssh line into a new Terminal tab; press Return there."))
                                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                                    cx.emit(SettingsEvent::SetUpForward { name: sign_in_name.clone(), line: line.clone(), local, remote: remote_port })
                                })),
                            move || format!("forward-set-up-{local}"),
                        )))
                    })
                    .when_some(why, |column, why| {
                        column.child(div().pl(px(15.0)).text_size(px(11.5)).line_height(px(16.0)).text_color(theme.text_dim).child(SharedString::from(why)))
                    })
            })
            .collect();
        let add_name = name.to_string();
        let ports_ready = !self.computers.port_here.read(cx).text().trim().is_empty() && !self.computers.port_there.read(cx).text().trim().is_empty();
        div()
            .ml(px(controls::LG))
            .mt(px(controls::HAIR))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(tr_f!(
                "Ports of {name} shown on {}, while {name} is open",
                crate::this_computer::in_a_sentence(), name = name
            ))))
            .children(rows)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(self.text_box("forward-local", &self.computers.port_here, false, window, cx).w(px(110.0)))
                    .child(div().text_color(theme.text_dim).child("\u{2192}"))
                    .child(self.text_box("forward-remote", &self.computers.port_there, false, window, cx).w(px(150.0)))
                    .child(self.text_box("forward-label", &self.computers.port_label, false, window, cx).flex_1()),
            )
            .child(self.foot_line(
                self.computers.port_note.clone().map(SharedString::from),
                vec![self.form_act(format!("add-forward-{ix}"), tr!("Forward port"), form::Act::Use, ports_ready, move |this, window, cx| this.add_forward(&add_name, window, cx), cx)],
            ))
    }

    /// What the far disk offers for the path that is typed there, when its folder has been listed.
    fn offers(&self, name: &str, cx: &gpui_kit::App) -> Vec<String> {
        let typed = self.computers.path_there.read(cx).text().to_string();
        match &self.computers.listing {
            Some(listing) if listing.machine == name && listing.folder == transfer::split_typed(&typed).0 => transfer::offered(&typed, &listing.items, 8),
            _ => Vec::new(),
        }
    }

    /// Sending a file to a computer and fetching one from it.
    fn files_block(&self, name: &str, ix: usize, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let offers = self.offers(name, cx);
        let here = self.computers.path_here.read(cx).text().trim().to_string();
        let moving = self.computers.moving.as_ref().filter(|moving| moving.machine() == name);
        let (send_name, fetch_name) = (name.to_string(), name.to_string());
        // The sheet holds one file for all the computers: while one is asked about or is on its way no line can start another (a press would be turned away), and a question that waits is its own line's.
        let idle = !is_live(self.computers.moving.as_ref()) && !matches!(moving, Some(Moving::Confirming { .. }));
        div()
            .ml(px(controls::LG))
            .mt(px(controls::HAIR))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(tr!("Nothing is written over without asking")))
            .child(self.text_box("files-here", &self.computers.path_here, false, window, cx))
            .child(self.text_box("files-there", &self.computers.path_there, false, window, cx))
            .when(!offers.is_empty(), |column| {
                column.child(div().flex().flex_wrap().items_center().gap(px(6.0)).children(offers.into_iter().enumerate().map(|(n, offer)| {
                    let shown = offer.rsplit('/').find(|part| !part.is_empty()).unwrap_or(&offer).to_string() + if offer.ends_with('/') { "/" } else { "" };
                    named(
                        widgets::chip(("far-offer", n), SharedString::from(shown), false, theme).on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| {
                                let text = offer.clone();
                                this.computers.path_there.update(cx, |field, cx| field.preset(&text, window, cx));
                                this.look_far(cx);
                                let focus = this.computers.path_there.read(cx).focus.clone();
                                window.focus(&focus, cx);
                                cx.notify();
                            },
                        )),
                        move || format!("far-offer-{n}"),
                    )
                })))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(named(
                        widgets::button(("send-file", ix), tr!("Send file"), Kind::Secondary, theme)
                            .disabled(!idle || here.is_empty())
                            .when(!idle || here.is_empty(), |button| button.tooltip(if idle { tr!("Type a path first") } else { tr!("A file is moving") }))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.start_moving(&send_name, transfer::Direction::Send, cx))),
                        move || format!("send-file-{ix}"),
                    ))
                    .child(named(
                        widgets::button(("fetch-file", ix), tr!("Fetch file"), Kind::Secondary, theme)
                            .disabled(!idle)
                            .when(!idle, |button| button.tooltip(tr!("A file is moving")))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.start_moving(&fetch_name, transfer::Direction::Fetch, cx))),
                        move || format!("fetch-file-{ix}"),
                    ))
                    .child(div().flex_1()),
            )
            .when_some(moving, |column, moving| column.child(self.moving_row(moving, ix, cx)))
    }

    /// How the Computer of a file that is on its way is said while it goes: by its name while the name is reached as it was when the far end was asked, and by the host that was asked once the file
    /// points the name elsewhere (the file was told to stop then, and may still end whole), as `moved` says of its end. The host is the first of what `transfer::target_of` joins.
    fn named_as_asked(&self, name: &str, plan: &transfer::Plan) -> String {
        if self.machine_named(name).is_some_and(|now| transfer::target_of(&now) == plan.target) {
            return name.to_string();
        }
        plan.target.split('\u{1f}').next().filter(|host| !host.is_empty()).unwrap_or(name).to_string()
    }

    /// How the file that is moving stands: the question, the count, the way to end it, or what came of it.
    fn moving_row(&self, moving: &Moving, ix: usize, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let cancel = |label: &'static str, cx: &mut Context<Self>| {
            named(
                widgets::chip(("transfer-cancel", ix), label, false, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.cancel_moving(cx))),
                move || format!("transfer-cancel-{ix}"),
            )
        };
        let line = |text: String, color: Hsla| div().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(SharedString::from(text));
        match moving {
            Moving::Preparing { machine, .. } => div().flex().flex_col().child(line(tr_f!("Asking {machine}\u{2026}", machine = machine), theme.text_dim)),
            Moving::Confirming { machine, plan, .. } => div()
                .flex()
                .flex_col()
                .gap(px(controls::XS))
                .children(route_lines(plan, machine).into_iter().map(|text| line(text, theme.text_dim)))
                .children(plan.confirm.iter().map(|confirm| line(confirm.words(), theme.warn)))
                .child(
                    div()
                        .flex()
                        .gap(px(controls::SM))
                        .child(named(
                            widgets::chip(("transfer-go", ix), tr!("Go on"), true, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.confirm_moving(cx))),
                            move || format!("transfer-go-{ix}"),
                        ))
                        .child(cancel(tr!("Cancel"), cx)),
                ),
            Moving::Underway { machine, plan, done, cancel: flag, .. } => {
                let fraction = if plan.size == 0 { 1.0 } else { (*done as f32 / plan.size as f32).clamp(0.0, 1.0) };
                let ending = flag.load(Ordering::SeqCst);
                let [_, from, to] = route_lines(plan, &self.named_as_asked(machine, plan));
                div()
                    .flex()
                    .flex_col()
                    .gap(px(controls::XS))
                    .child(line(from, theme.text_dim))
                    .child(line(to, theme.text_dim))
                    .child(line(
                        if ending {
                            tr!("Stopping\u{2026}").to_string()
                        } else if plan.direction == transfer::Direction::Send {
                            // A whole sentence for each way, not a verb put into one.
                            tr_f!("Sending {}: {} of {}", base_name(&plan.from), crate::figures::size_words(*done), crate::figures::size_words(plan.size))
                        } else {
                            tr_f!("Fetching {}: {} of {}", base_name(&plan.from), crate::figures::size_words(*done), crate::figures::size_words(plan.size))
                        },
                        theme.text_dim,
                    ))
                    .child(
                        div()
                            .h(px(controls::XS))
                            .w_full()
                            .shaped(Form::Round)
                            .tone(&theme, Tone::Sunken)
                            .child(div().h_full().shaped(Form::Round).bg(theme.text_dim).w(gpui_kit::relative(fraction))),
                    )
                    .child(div().flex().child(cancel(tr!("Cancel"), cx)))
            }
            Moving::Finished { words, failed, .. } => {
                div().flex().flex_col().children(words.lines().map(|text| line(text.to_string(), if *failed { theme.danger } else { theme.text_dim })))
            }
        }
    }

    /// What the two boxes of the sheet that sends and fetches hold, for tests: the path on this Mac, and the path on the other computer.
    #[cfg(test)]
    pub(super) fn transfer_fields(&self, cx: &gpui_kit::App) -> (String, String) {
        (self.computers.path_here.read(cx).text().to_string(), self.computers.path_there.read(cx).text().to_string())
    }

    /// What the computers' rows keep, for tests: one line for each thing that is going on or was done.
    pub(super) fn describe_computers(&self) -> String {
        let mut out = String::new();
        for machine in &self.config.machines {
            let name = machine.name.trim();
            match self.computers.updates.get(name) {
                Some(Updating::Busy(words)) => out.push_str(&format!("  update {name}: busy: {words}\n")),
                Some(Updating::Done { words, reconnect }) => out.push_str(&format!("  update {name}: done{}: {words}\n", if *reconnect { ", reconnect offered" } else { "" })),
                Some(Updating::Failed(why)) => out.push_str(&format!("  update {name}: failed: {}\n", why.replace('\n', " / "))),
                Some(Updating::Reconnecting(_)) => out.push_str(&format!("  update {name}: reconnecting\n")),
                None => {}
            }
            if let Some(build) = self.computers.previous.get(name) {
                out.push_str(&format!("  roll back {name}: to {build}\n"));
            }
            if let Some(ts) = crate::tailscale::note_for(name) {
                out.push_str(&format!("  tailscale {name}: {ts}\n"));
            }
            if let Some(info) = crate::config::State::wake_for(name) {
                out.push_str(&format!("  wake {name}: {} {}\n", info.mac, info.broadcast));
            }
            if crate::wake::wake_sent(name) {
                out.push_str(&format!("  wake {name}: {}\n", crate::wake::WAKE_SENT_MESSAGE));
            }
            for one in self.config.forwards_of(name) {
                let state = if one.on { forward::state(name, one.local).map(|state| format!("{}{}", state.word(), state.why().map(|why| format!(" ({why})")).unwrap_or_default())) } else { None };
                out.push_str(&format!(
                    "  forward {}: {} -> {}{}, {}\n",
                    one.name,
                    one.local,
                    one.remote,
                    one.label.as_ref().map(|label| format!(" ({label})")).unwrap_or_default(),
                    if !one.on { "off".to_string() } else { state.unwrap_or_else(|| "waits for the computer".to_string()) }
                ));
            }
        }
        if let Some((name, block)) = &self.computers.open {
            out.push_str(&format!("  computer block open: {name} {block:?}\n"));
        }
        if let Some(note) = &self.computers.port_note {
            out.push_str(&format!("  forward note: {note}\n"));
        }
        match &self.computers.moving {
            Some(Moving::Preparing { machine, .. }) => out.push_str(&format!("  transfer: asking {machine}\n")),
            Some(Moving::Confirming { machine, plan, .. }) => {
                out.push_str(&format!("  transfer: waits for a yes on {machine}: {}\n", plan.confirm.iter().map(transfer::Confirm::words).collect::<Vec<_>>().join(" ")))
            }
            Some(Moving::Underway { machine, plan, done, .. }) => out.push_str(&format!(
                "  transfer: {} {} with {machine}: {} of {}\n",
                if plan.direction == transfer::Direction::Send { "sending" } else { "fetching" },
                base_name(&plan.from),
                crate::figures::size_words(*done),
                crate::figures::size_words(plan.size)
            )),
            Some(Moving::Finished { machine, words, failed }) => {
                out.push_str(&format!("  transfer: {} with {machine}: {}\n", if *failed { "failed" } else { "done" }, words.replace('\n', " / ")))
            }
            None => {}
        }
        if let Some(listing) = &self.computers.listing {
            out.push_str(&format!("  far listing: {} {:?}: {} items\n", listing.machine, listing.folder, listing.items.len()));
        }
        out.push_str(&self.describe_meter_line(THIS_MAC_KEY, &controls::Host::ThisMac.in_a_list()));
        for machine in &self.config.machines {
            let name = machine.name.trim();
            out.push_str(&self.describe_meter_line(name, name));
        }
        out
    }

    fn describe_meter_line(&self, key: &str, display_name: &str) -> String {
        let slug = probe::slug(display_name, || "computer".to_string());
        let state = self.meter_state_of(key);
        let ring = self.computers.meters.get(key);
        let latest = ring.and_then(Ring::latest);
        let show_values = matches!(state, MeterState::Live(_) | MeterState::Stale);
        let fmt_pct = |val: Option<f32>| -> String {
            match val.filter(|_| show_values) {
                Some(pct) => format!("{}%", crate::figures::percent_shown(f64::from(pct))),
                None => "\u{2014}".to_string(),
            }
        };
        let cpu = fmt_pct(latest.and_then(|r| r.cpu));
        let mem = fmt_pct(latest.map(|r| r.memory));
        let disk = fmt_pct(latest.map(|r| r.disk));
        let samples = ring.map_or(0, |r| r.readings().len());
        format!(
            "  meters {display_name} (computer-meters-{slug}): CPU {cpu}, Memory {mem}, Disk {disk} | {} ({samples} samples)\n",
            state.words()
        )
    }

    /// One computer's meter line: three meters (`CPU`, `Memory`, `Disk`), each with a percentage number and 10 small history
    /// bars in the muted tone (`warn` tone from 90%), plus one state word.
    fn meter_line(&self, key: &str, display_name: &str) -> Div {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let slug = probe::slug(display_name, || "computer".to_string());
        let probe_name = format!("computer-meters-{slug}");
        let state = self.meter_state_of(key);
        let ring = self.computers.meters.get(key);
        let latest = ring.and_then(Ring::latest);
        let show_values = matches!(state, MeterState::Live(_) | MeterState::Stale);

        let readings: Vec<Reading> = ring.map(|r| r.readings().iter().copied().collect()).unwrap_or_default();
        let pad = loadmeter::RING_LEN.saturating_sub(readings.len());
        let cpu_bars: Vec<Option<f32>> = std::iter::repeat_n(None, pad)
            .chain(readings.iter().map(|r| if show_values { r.cpu } else { None }))
            .collect();
        let mem_bars: Vec<Option<f32>> = std::iter::repeat_n(None, pad)
            .chain(readings.iter().map(|r| show_values.then_some(r.memory)))
            .collect();
        let disk_bars: Vec<Option<f32>> = std::iter::repeat_n(None, pad)
            .chain(readings.iter().map(|r| show_values.then_some(r.disk)))
            .collect();

        let one_meter = |label: &'static str, value: Option<f32>, bars: Vec<Option<f32>>| -> Div {
            let shown = value.filter(|_| show_values);
            let value_words = match shown {
                Some(pct) => format!("{:>3}%", crate::figures::percent_shown(f64::from(pct))),
                None => "\u{2014}".to_string(),
            };
            let value_color = match shown {
                Some(pct) if pct >= loadmeter::WARN_FROM_PERCENT => theme.warn,
                Some(_) => theme.text_dim,
                None => theme.text_faint,
            };
            let spark = div()
                .flex_none()
                .h(px(10.0))
                .flex()
                .items_end()
                .gap(px(1.5))
                .children(bars.into_iter().map(|sample| {
                    let bar_h = match sample {
                        Some(pct) => (pct.clamp(0.0, 100.0) / 100.0 * 10.0).max(2.0),
                        None => 2.0,
                    };
                    let bar_color = match sample {
                        Some(pct) if pct >= loadmeter::WARN_FROM_PERCENT => theme.warn,
                        Some(_) => theme.text_dim,
                        None => theme.card_border,
                    };
                    div()
                        .w(px(2.5))
                        .h(px(10.0))
                        .shaped(Form::Round)
                        .tone(&theme, Tone::Sunken)
                        .flex()
                        .items_end()
                        .child(div().w_full().h(px(bar_h)).shaped(Form::Round).bg(bar_color))
                }));
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(5.0))
                .child(div().text_size(px(11.5)).text_color(theme.text_dim).child(label))
                .child(spark)
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(11.5))
                        .text_color(value_color)
                        .child(SharedString::from(value_words)),
                )
        };

        let state_color = match &state {
            MeterState::Live(_) | MeterState::Waiting => theme.text_faint,
            MeterState::Stale | MeterState::Update => theme.warn,
            MeterState::Offline => theme.danger,
        };

        named(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(controls::MD))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(controls::MD))
                        .child(one_meter(tr!("CPU"), latest.and_then(|r| r.cpu), cpu_bars))
                        .child(one_meter(tr!("Memory"), latest.map(|r| r.memory), mem_bars))
                        .child(one_meter(tr!("Disk"), latest.map(|r| r.disk), disk_bars)),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(11.5))
                        .text_color(state_color)
                        .child(SharedString::from(state.words())),
                ),
            move || probe_name,
        )
    }

    /// The line of a computer in "Your computers", the same for this Mac and for the ones that were added: its name and where ssh goes,
    /// and at the right a chevron; and where there is something to say of how it stands, a dot before the name and the one word of its
    /// state at the right (a computer that is fine and this Mac say nothing: the room of the dot stays, so the name keeps its place). A
    /// press on the line (`machine-row-…`) opens what there is to say of the computer under it, and puts it away again; what stands
    /// beside the press (the `Check` of a computer that was never asked) is not part of it. The line is as high as every line of a list.
    fn computer_line(&self, line: Line, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let open = self.computers.unfolded.contains(&line.key);
        let key = line.key;
        let row_probe = format!("machine-row-{}", line.probe);
        let state_probe = format!("machine-state-{}", line.probe);
        let id = SharedString::from(format!("machine-line-{}", line.probe));
        let press = named(
            self.row_stop(
            self.press_area()
                .id(id)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_computer(&key, cx)))
                .child(match line.dot {
                    Some(color) => widgets::dot(color, 8.0),
                    // The room of the dot is kept where there is no dot, so that a computer that goes from asking to fine does not move its name.
                    None => div().size(px(8.0)).flex_none(),
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.5))
                                .font_weight(crate::theme::medium())
                                .text_color(theme.text)
                                .child(SharedString::from(line.name)),
                        )
                        .when_some(line.host, |row, host| {
                            row.child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .font_family(SharedString::from(self.config.font.family.clone()))
                                    .text_size(px(11.5))
                                    .text_color(theme.text_dim)
                                    .child(SharedString::from(host)),
                            )
                        }),
                )
                .when_some(line.state, |row, (word, color)| {
                    row.child(named(
                        div().flex_none().text_size(px(12.0)).text_color(color).child(SharedString::from(word)),
                        move || state_probe.clone(),
                    ))
                })
                .child(glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_faint))
                .children(self.bring_mark(&row_probe)),
                &row_probe,
                cx,
            ),
            move || row_probe.clone(),
        );
        self.list_row_to_press().child(press)
    }

    /// A search for what is behind a computer's row (a forward, the files that go to it, the update there, its key) that picks the list of
    /// computers is taken to that row with it open: the first computer that was added, the only one when there is one (P3-13 of the
    /// third audit). A row that is already open is left as it is, and so is a list that has no computer yet.
    pub(super) fn open_the_computer_behind(&mut self, page: Page, title: &str, typed: &str) {
        if page != Page::Computers || title != tr!("Your computers") {
            return;
        }
        let behind = |word: &str| {
            word.chars().count() >= 3 && page_words::BEHIND_A_COMPUTER_ROW.split(' ').any(|known| known.starts_with(word))
        };
        if !typed.split_whitespace().any(behind) {
            return;
        }
        let names: Vec<String> = self.config.machines.iter().map(|machine| machine.name.trim().to_string()).collect();
        if names.iter().any(|name| self.computers.unfolded.contains(name)) {
            return;
        }
        if let Some(first) = names.into_iter().next() {
            self.computers.unfolded.insert(first);
        }
    }

    /// The row for this Mac in "Your computers": it is always ready, and so its line says nothing of how it stands (his A1152g); what there is to say of it (the meters) is under the line.
    fn this_mac_row(&self, cx: &mut Context<Self>) -> Div {
        // The line wears the name the person gave this Mac (`this_mac_name`); its probe names and the meter line's stay what they were, so a script
        // finds it by `this-mac` whatever it is called.
        let name = controls::Host::ThisMac.in_a_list().to_string();
        let open = self.computers.unfolded.contains(THIS_MAC_KEY);
        let line = self.computer_line(
            Line {
                probe: "this-mac".to_string(),
                key: THIS_MAC_KEY.to_string(),
                name: self.this_mac_shown(),
                host: None,
                state: None,
                dot: None,
            },
            cx,
        );
        div().flex_none().flex().flex_col().child(line).when(open, |row| {
            row.child(div().flex_none().pl(px(UNDER_NAME)).pr(px(controls::MD)).pb(px(controls::MD)).child(self.meter_line(THIS_MAC_KEY, &name)))
        })
    }

    pub(super) fn computers_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        #[cfg(test)]
        let words = page_words::COMPUTERS_WORDS;
        // The button that adds a computer stands close under the list, in the block of the list: a block of its own had the room that the sections of a page have between them, and
        // a button that is nearer to the fold under it than to the list it adds to is read as the first thing of that fold. A search for `Add a computer` is still given the button's own entry.
        let list = div().w_full().flex_none().flex().flex_col().gap(px(ADD_UNDER_LIST)).child(self.machine_list(window, cx)).child(self.machine_add(window, cx));
        let mut items = vec![
            Item::Block { label: tr!("Your computers"), #[cfg(test)] words, body: list.into_any_element() },
            Item::Within { title: tr!("Add a computer"), #[cfg(test)] detail: String::new(), #[cfg(test)] words },
        ];
        // Behind `More`, what is set once and not looked at again, last so that nothing above it moves: what this Mac is called in the list of tabs and in the list above
        // (`this_mac_name_row.rs`), whether the list is only the computers that answer (his A1046c, once there is a computer in it), and the agent that ssh asks for keys, which stands whether or not
        // there is a computer (Rex Beta's page has its SSH group always): a person who has none yet is the one who wants to know that ssh can reach their keys before the first is added.
        let mut more = vec![self.this_mac_name_row(window, cx)];
        // What the line of the fold says it holds: the name, the switch where there is a computer, and the agent of ssh, which are rows and a few lines of their own.
        let mut things = 2;
        if !self.config.machines.is_empty() {
            let only_online = self.switch("computers-only-online", self.config.computers_only_online, Pick::ComputersOnlyOnline, cx);
            more.push(self.calm_row(calm::Row::new(tr!("Only online")).hint(only_online_about()).words(ONLY_ONLINE_WORDS), only_online));
            things += 1;
        }
        more.extend(self.ssh_agent_items(window, cx));
        // The one line about where the list is kept and when Cursio connects (`build134_rex_small_words`) stands at the foot of the fold, once there is a list for it to speak of; it has no label, so a search does not list it.
        if !self.config.machines.is_empty() {
            let line = div().px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(tr!(page_words::COMPUTERS_FOOTER));
            more.push(Item::Block { label: "", #[cfg(test)] words: "", body: line.into_any_element() });
        }
        items.push(self.calm_more_of(calm::MoreFold { id: MORE_ID }, things, more, cx));
        // One quiet line, last, where nothing above it moves for it: git has been several times slower than its work needs (`git_pace`), which on Windows is most often an antivirus that scans what
        // git opens. A scripted run may say it is so on any system, to have the line drawn.
        if (super::mac_only::windows_here() || crate::git_pace::drawn_anywhere()) && crate::git_pace::slow().is_some() {
            items.push(Item::About(tr!(page_words::GIT_SLOW)));
        }
        items
    }

    /// Whether anything behind `More` of the page has been set, so that the fold is open when the page is: this Mac has a name, the list is the computers that answer, or ssh asks another agent.
    pub(super) fn computers_more_is_set(config: &Config) -> bool {
        !config.this_mac_name.trim().is_empty() || config.computers_only_online || config.ssh_agent != crate::ssh_agent::Choice::System
    }

    /// Whether the file lists the computer as disconnected (`computers_disconnected`, b4147): nothing of it is held, so what it said when it was last asked is not what it says now.
    pub(super) fn is_disconnected(&self, name: &str) -> bool {
        crate::machines::presence::is_in(&self.config.computers_disconnected, name)
    }

    /// `Disconnect` under a computer's line: the list of the disconnected with its name on it is picked, and the window lets the computer go as it takes the file up. The entry stays.
    fn disconnect_machine(&mut self, name: &str, cx: &mut Context<Self>) {
        let list = crate::machines::presence::list_after(&self.config.computers_disconnected, name, crate::machines::presence::Verb::Disconnect);
        self.pick(Pick::ComputersDisconnected(list), cx);
    }

    /// How a computer of the list stands, in a word, in what colour of the word and of the dot that says it before the word is read.
    /// A computer that was never asked has neither: it has a `Check` where the word would be. The line draws them only where it has something to say (`says_how_it_stands`):
    /// a computer that is ready is told here as `Ready` for the list that a script reads (`describe_computer_lines`), and its line shows neither the dot nor the word.
    pub(super) fn standing_of(&self, name: &str) -> Option<(String, Hsla, Hsla)> {
        let theme = self.theme;
        // A computer that was disconnected holds nothing, whatever it said when it was last asked.
        if self.is_disconnected(name) {
            return Some((tr!("Disconnected").to_string(), theme.text_faint, theme.text_faint));
        }
        Some(match self.standing.get(name)? {
            Standing::Trying => (tr!("Checking\u{2026}").to_string(), theme.text_dim, theme.text_faint),
            Standing::Installing => (tr!("Installing\u{2026}").to_string(), theme.text_dim, theme.text_faint),
            Standing::Reached(_) => (tr!("Ready").to_string(), theme.ok, theme.ok),
            Standing::Failed(why) => match failed_needs(why) {
                Some(needs @ remote::Needs::Cursio) => (needs.title().to_string(), theme.warn, theme.waiting),
                Some(needs) => (needs.title().to_string(), theme.danger, theme.danger),
                None => (tr!("Offline").to_string(), theme.danger, theme.danger),
            },
        })
    }

    /// What a computer says under its line, from how it stands: one sentence, and the one thing to do about it. A computer that
    /// is ready and as new as this Mac says nothing; one that was never asked has nothing to say yet. The words are those of
    /// `remote::row_state` (what is wrong) and of the wake and tailscale notes, moved here from the line they stood on.
    pub(super) fn computer_told(&self, machine: &MachineConfig) -> Option<Told> {
        let theme = self.theme;
        let (name, host) = (machine.name.trim(), machine.host.as_str());
        // Nothing is said under the line of a computer that was disconnected: it is not asked of anything, and what it said before is old.
        if self.is_disconnected(name) {
            return None;
        }
        let said = |sentence: String, color: Hsla| Told { sentence, color, mend: None, how: None, details: None };
        Some(match self.standing.get(name)? {
            Standing::Trying => Told { mend: Some(Mend::Stop), ..said(tr_f!("Asking {host}\u{2026}", host = host), theme.text_dim) },
            Standing::Installing => said(tr_f!("Putting Cursio on {host}\u{2026}", host = host), theme.text_dim),
            Standing::Reached(put) => match (self.builds.get(name).filter(|build| build.is_behind()), put) {
                (Some(build), _) => {
                    let sentence = match build {
                        remote::Build::Other(id) => tr_f!("{name} has another build of Cursio: {id}, not {}", crate::BUILD, id = id, name = name),
                        _ => tr_f!("{name} has an older Cursio", name = name),
                    };
                    Told { mend: Some(Mend::Update), ..said(sentence, theme.warn) }
                }
                (None, Some(put)) => said(tr_f!("Cursio is installed at {put} and answers", put = put), theme.text_dim),
                (None, None) => return None,
            },
            Standing::Failed(why) => {
                let needs = failed_needs(why);
                let missing = needs == Some(remote::Needs::Cursio);
                let (_, line, how) = remote::row_state(needs, false, true, host);
                let wake = crate::config::State::wake_for(name);
                let wake_sent = crate::wake::wake_sent(name);
                // What was just done comes first, then what is known of why a computer that does not answer does not (tailscale),
                // then what the refusal says.
                let sentence = if let Some(why) = self.computers.wake_failed.get(name) {
                    tr_f!("Wake could not be sent: {why}", why = why)
                } else if wake_sent {
                    crate::wake::WAKE_SENT_MESSAGE.to_string()
                } else if let Some(note) = crate::tailscale::note_for(name).filter(|_| needs.is_none()) {
                    note
                } else {
                    line.unwrap_or_default()
                };
                // When it last answered is a fact of this run and is said after the sentence of what is wrong, so that a person can tell a computer that has just gone from one that was
                // never there.
                let sentence = match self.last_answered(name) {
                    Some(heard) => format!("{sentence} {heard}."),
                    None => sentence,
                };
                // A key that changed and another build there are not mended by a second try, and their sentence does not say what is to be
                // done: the line that is shut points to the advice under its arrow, and the line that is open has the advice in front of it
                // and offers the try that comes after it. (A login that is refused and a key never trusted say what to do in the sentence.)
                let advice_first = how.is_some()
                    && matches!(needs, Some(remote::Needs::HostKey { changed: true } | remote::Needs::Build))
                    && !self.computers.unfolded.contains(name);
                // A login that ssh could not make without asking (a password, the passphrase of a key, a yes to a host's key that was never trusted) is mended in a terminal,
                // where it can ask: the strip offers that, and Try again is under the line, for after it.
                let set_up = needs.filter(|needs| needs.asks_by_hand()).and_then(|_| remote::setup_line(machine));
                let mend = match (wake, set_up) {
                    _ if missing => Mend::Install,
                    (Some(info), _) if needs.is_none() && !wake_sent => Mend::Wake(info),
                    _ if advice_first => Mend::SeeHow,
                    (_, Some(line)) => Mend::SetUp(line),
                    _ => Mend::TryAgain,
                };
                // What ssh said, as it came: the part before the explanation that `remote::explain` adds to it.
                let raw = why.split_once("\n\n").map_or(why.as_str(), |(ssh, _)| ssh).trim().to_string();
                Told {
                    sentence,
                    color: if missing { theme.warn } else { theme.danger },
                    mend: Some(mend),
                    how,
                    details: Some(raw).filter(|raw| !raw.is_empty()),
                }
            }
        })
    }

    /// What the lines of the computers say, for tests and scripts (`controls` has the boxes, not the words): the word of each, the sentence
    /// under it and the button beside the sentence, and whether the line is pressed open.
    pub(super) fn describe_computer_lines(&self) -> Option<String> {
        if self.config.machines.is_empty() {
            return None;
        }
        let lines: Vec<String> = self
            .config
            .machines
            .iter()
            .map(|machine| {
                let name = machine.name.trim();
                let word = self.standing_of(name).map_or_else(|| "not asked".to_string(), |(word, _, _)| word);
                let told = self
                    .computer_told(machine)
                    .map(|told| {
                        let mend = match told.mend {
                            Some(Mend::TryAgain) => " | Try again",
                            Some(Mend::Install) => " | Install Cursio",
                            Some(Mend::Wake(_)) => " | Wake",
                            Some(Mend::Update) => " | Update Cursio",
                            Some(Mend::SeeHow) => " | See what to do",
                            Some(Mend::SetUp(_)) => " | Set up in a Terminal tab",
                            Some(Mend::Stop) => " | Stop",
                            None => "",
                        };
                        format!(" | {}{mend}", told.sentence)
                    })
                    .unwrap_or_default();
                format!("{name}: {word}{told}{}", if self.computers.unfolded.contains(name) { " | open" } else { "" })
            })
            .collect();
        Some(lines.join("; "))
    }

    /// The command typed into the Terminal tab that sets the Computer `name` up has ended (`SettingsEvent::SetUpComputer`, `WorkspaceEvent::SetUpEnded`): the Computer is asked again, once,
    /// by the check that `Check` runs, and its row says what comes back instead of the sentence that sent the person to the tab. A Computer that is being asked already is not asked twice,
    /// and one that is no longer on the list is not asked at all.
    pub fn computer_set_up_ended(&mut self, name: &str, cx: &mut Context<Self>) {
        self.try_machine(name.trim(), cx);
    }

    /// A press on the line of a computer: what there is to say of it opens under the line, or is put away again.
    pub(super) fn toggle_computer(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.computers.unfolded.remove(key) {
            if self.computers.menu.as_ref().is_some_and(|(open, _)| open == key) {
                self.computers.menu = None;
            }
        } else {
            self.computers.unfolded.insert(key.to_string());
        }
        cx.notify();
    }

    /// The one button of a strip: what to do about the sentence that stands beside it.
    fn mend_button(&self, mend: Mend, ix: usize, name: &str, asking: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let name = name.to_string();
        match mend {
            Mend::TryAgain => named(
                widgets::button(("try-machine", ix), tr!("Try again"), Kind::Secondary, theme)
                    .disabled(asking)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.try_machine(&name, cx))),
                move || format!("try-machine-{ix}"),
            )
            .into_any_element(),
            Mend::Install => named(
                widgets::button(("install-machine", ix), tr!("Install Cursio"), Kind::Secondary, theme)
                    .tooltip(tr!(INSTALL_TOOLTIP))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.install_machine(&name, cx))),
                move || format!("install-machine-{ix}"),
            )
            .into_any_element(),
            Mend::Wake(info) => named(
                widgets::button(("wake-machine", ix), tr!("Wake"), Kind::Secondary, theme).tooltip(crate::wake::WAKE_TOOLTIP).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.wake_machine(&name, &info, cx)),
                ),
                || "machine-wake".to_string(),
            )
            .into_any_element(),
            Mend::Update => named(
                widgets::button(("behind-machine", ix), tr!("Update Cursio"), Kind::Secondary, theme)
                    .disabled(asking)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.update_machine(&name, false, cx))),
                move || format!("behind-machine-{ix}"),
            )
            .into_any_element(),
            Mend::SeeHow => named(
                widgets::button(("howto-machine", ix), tr!("See what to do"), Kind::Secondary, theme).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.computers.unfolded.insert(name.clone());
                        cx.notify();
                    },
                )),
                move || format!("howto-machine-{ix}"),
            )
            .into_any_element(),
            // The line is TYPED into the new tab and not run, as an install's is (`SettingsEvent::TypeInNewTab`): it is seen there and the Return is the person's. The tab is
            // followed with the Computer's name, and the end of its command asks the Computer again (`computer_set_up_ended`).
            Mend::SetUp(line) => named(
                widgets::button(("setup-machine", ix), tr!("Set up in a Terminal tab"), Kind::Secondary, theme)
                    .tooltip(tr!("Types the ssh line into a new Terminal tab; press Return there."))
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::SetUpComputer { name: name.clone(), line: line.clone() }))),
                move || format!("setup-machine-{ix}"),
            )
            .into_any_element(),
            Mend::Stop => named(
                widgets::button(("stop-machine", ix), tr!("Stop"), Kind::Secondary, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.stop_check(&name, cx))),
                move || format!("stop-machine-{ix}"),
            )
            .into_any_element(),
        }
    }

    /// The strip under the line of a computer that has something to say: the one sentence and the one button that goes with it. The
    /// room for it is kept from the press that asks (`reach` marks the computer in the same call), so that the answer lands in room
    /// that is there and moves nothing; a computer that answers that it is ready has no more to say and gives the room back.
    fn computer_strip(&self, ix: usize, name: &str, told: Told, asking: bool, cx: &mut Context<Self>) -> Div {
        // A sentence that is too long for the card goes on under itself: it carries the way on, and a cut one says nothing.
        div()
            .flex_none()
            .min_h(px(ANSWER_ROOM))
            .pl(px(UNDER_NAME))
            .pr(px(controls::MD))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .child(named(
                div().flex_1().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(told.color).child(SharedString::from(glued_end(&told.sentence))),
                move || format!("machine-told-{ix}"),
            ))
            .when_some(told.mend, |strip, mend| strip.child(self.mend_button(mend, ix, name, asking, cx)))
    }

    /// What a computer of the list says when its line is pressed open: what it is doing (the meters), or what to do about what is
    /// wrong (the advice, and what ssh said as it came, behind `Details`), then what can be done with it.
    fn computer_unfolded(&self, ix: usize, name: &str, told: Option<&Told>, strip_tries: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let standing = self.standing.get(name);
        let disconnected = self.is_disconnected(name);
        let reached = !disconnected && matches!(standing, Some(Standing::Reached(_)));
        let failed = !disconnected && matches!(standing, Some(Standing::Failed(_)));
        let asking = self.asking(name);
        let same_build = reached && matches!(self.builds.get(name), Some(remote::Build::Same));
        let details = told.and_then(|told| told.details.clone());
        let details_open = self.computers.details_open.contains(name);
        let menu_at = self.computers.menu.as_ref().filter(|(open, _)| open == name).map(|(_, at)| *at);
        let menu_open = menu_at.is_some();
        let (try_name, open_name, forget_name, more_name, details_name, rename_name, disconnect_name) =
            (name.to_string(), name.to_string(), name.to_string(), name.to_string(), name.to_string(), name.to_string(), name.to_string());
        let line_of = |text: SharedString, color: Hsla| div().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(text);
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .pl(px(UNDER_NAME))
            .pr(px(controls::MD))
            .pb(px(controls::MD))
            .when(reached, |column| column.child(self.meter_line(name, name)))
            .when(same_build, |column| column.child(line_of(crate::remote::same_version_line().into(), theme.text_dim)))
            .when_some(told.and_then(|told| told.how.clone()), |column, how| {
                column.child(named(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .text_color(theme.text_dim)
                        .children(how.lines().map(|line| div().child(SharedString::from(line.to_string())))),
                    move || format!("machine-how-{ix}"),
                ))
            })
            .when_some(details.clone().filter(|_| details_open), |column, raw| {
                column.child(named(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .font_family(SharedString::from(self.config.font.family.clone()))
                        .text_size(px(11.5))
                        .line_height(px(16.0))
                        .text_color(theme.text_dim)
                        .children(raw.lines().map(|line| div().child(SharedString::from(line.to_string())))),
                    move || format!("machine-raw-{ix}"),
                ))
            })
            .child(self.computer_looks_rows(ix, name, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .when(reached, |row| {
                        row.child(named(
                            widgets::button(("open-machine", ix), tr!("Open"), Kind::Secondary, theme)
                                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenMachine(open_name.clone())))),
                            move || format!("open-machine-{ix}"),
                        ))
                        .child(named(
                            named(
                                controls::icon_button(("more-machine", ix), assets::MORE, theme)
                                    .selected(menu_open)
                                    .opens_list(menu_open)
                                    .tooltip(widgets::tip(tr!("More"), None, None, theme))
                                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                                        if this.computers.menu.as_ref().is_some_and(|(open, _)| open == &more_name) {
                                            this.computers.menu = None;
                                        } else {
                                            this.computers.menu = Some((more_name.clone(), event.position()));
                                        }
                                        cx.notify();
                                    })),
                                move || format!("more-machine-{ix}"),
                            ),
                            move || format!("menu-machine-{ix}"),
                        ))
                    })
                    .when(failed && !strip_tries, |row| {
                        row.child(named(
                            widgets::button(("try-machine", ix), tr!("Try again"), Kind::Secondary, theme)
                                .disabled(asking)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.try_machine(&try_name, cx))),
                            move || format!("try-machine-{ix}"),
                        ))
                    })
                    .when(details.is_some(), |row| {
                        row.child(named(
                            widgets::chip(("details-machine", ix), tr!("Details"), details_open, theme).h(px(22.0)).on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    if !this.computers.details_open.remove(&details_name) {
                                        this.computers.details_open.insert(details_name.clone());
                                    }
                                    cx.notify();
                                },
                            )),
                            move || format!("details-machine-{ix}"),
                        ))
                    })
                    .child(named(
                        widgets::button(("rename-machine", ix), tr!("Rename"), Kind::Secondary, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.toggle_renaming(&rename_name, window, cx))),
                        move || format!("rename-machine-{ix}"),
                    ))
                    .when(crate::machines::presence::Presence::of(None, disconnected).can(crate::machines::presence::Verb::Disconnect), |row| {
                        row.child(named(
                            widgets::button(("disconnect-machine", ix), tr!("Disconnect"), Kind::Secondary, theme)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.disconnect_machine(&disconnect_name, cx))),
                            move || format!("disconnect-machine-{ix}"),
                        ))
                    })
                    .child(div().flex_1())
                    .child(named(
                        controls::icon_button(("forget-machine", ix), assets::CLOSE, theme)
                            .on(Tone::Card)
                            .tooltip(widgets::tip(tr!("Remove this computer"), Some(tr!("Nothing on that computer is touched")), None, theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.forget_machine(forget_name.clone(), cx))),
                        move || format!("forget-machine-{ix}"),
                    )),
            )
            .when_some(menu_at, |column, at| column.child(self.computer_menu_layer(name, ix, at, cx)))
    }

    /// One computer of the list: its line, under it the strip when it has something to say, and under that, when the line is pressed
    /// open, what there is to say of it and what can be done with it.
    fn computer_row(&self, ix: usize, machine: &MachineConfig, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let name = machine.name.trim().to_string();
        let standing = self.standing.get(&name);
        // A computer that was disconnected is neither ready nor failed here, and nothing asks it anything: its line has `Connect` in place of `Check`.
        let disconnected = self.is_disconnected(&name);
        let reached = !disconnected && matches!(standing, Some(Standing::Reached(_)));
        let failed = !disconnected && matches!(standing, Some(Standing::Failed(_)));
        let missing = !disconnected && matches!(standing, Some(Standing::Failed(why)) if remote::is_missing(why));
        let asking = self.asking(&name);
        if reached {
            crate::wake::clear_sent(&name);
            crate::tailscale::clear_episode(&name);
        } else if failed && !missing && !cfg!(test) {
            let (tx, rx) = futures::channel::oneshot::channel();
            crate::tailscale::ask_once(&name, &machine.host, move |note| {
                let _ = tx.send(note);
            });
            cx.spawn(async move |this, cx| {
                if let Ok(Some(_)) = rx.await {
                    let _ = this.update(cx, |_, cx| cx.notify());
                }
            })
            .detach();
        }
        let open = self.computers.unfolded.contains(&name);
        let told = self.computer_told(machine);
        let strip_tries = told.as_ref().is_some_and(|told| matches!(told.mend, Some(Mend::TryAgain)));
        // A computer that answers says nothing on its line (his A1152g); the dot is there where the word is, and for a computer that was never asked a quiet one, with its `Check`.
        let says = says_how_it_stands(disconnected, standing);
        let state = self.standing_of(&name).filter(|_| says);
        let dot = says.then(|| state.as_ref().map_or(theme.text_faint, |(_, _, dot)| *dot));
        let try_name = name.clone();
        let connect_name = name.clone();
        let line = self
            .computer_line(
                Line {
                    probe: ix.to_string(),
                    key: name.clone(),
                    name: name.clone(),
                    host: (!machine.host.trim().eq_ignore_ascii_case(&name)).then(|| machine.host.clone()),
                    state: state.map(|(word, color, _)| (word, color)),
                    dot,
                },
                cx,
            )
            .when(standing.is_none() && !disconnected, |line| {
                line.child(div().flex_none().flex().items_center().child(named(
                    widgets::button(("try-machine", ix), tr!("Check"), Kind::Secondary, theme)
                        .disabled(asking)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.try_machine(&try_name, cx))),
                    move || format!("try-machine-{ix}"),
                )))
            })
            .when(disconnected, |line| {
                line.child(div().flex_none().flex().items_center().child(named(
                    widgets::button(("connect-machine", ix), tr!("Connect"), Kind::Secondary, theme)
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenMachine(connect_name.clone())))),
                    move || format!("connect-machine-{ix}"),
                )))
            });
        // The line is the thing that is taken by hand to put the computers in another order (`computer_order.rs`); this Mac's line is not.
        let line = self.reorderable(&name, ix, line, cx);
        let unfolded = open.then(|| self.computer_unfolded(ix, &name, told.as_ref(), strip_tries, cx));
        let renaming = (open && self.computers.renaming.as_deref() == Some(name.as_str())).then(|| self.rename_row(ix, window, cx));
        let work = if open { self.computer_work_rows(ix, &name, window, cx) } else { None };
        let strip = told.map(|told| self.computer_strip(ix, &name, told, asking, cx));
        let open_block = self.computers.open.as_ref().is_some_and(|(open, _)| open == &name);
        let has_update = self.computers.updates.contains_key(&name);
        let agents_open = reached && self.agents_there.as_deref() == Some(name.as_str());
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(line)
            .when_some(strip, |row, strip| row.child(strip))
            .when_some(unfolded, |row, unfolded| row.child(unfolded))
            .when_some(renaming, |row, renaming| row.child(renaming))
            .when_some(work, |row, work| row.child(work))
            .when(open && (open_block || has_update), |row| {
                row.child(div().flex_none().px(px(controls::MD)).pb(px(controls::MD)).child(self.computers_under(&name, ix, window, cx)))
            })
            .when(open && agents_open, |row| row.child(div().flex_none().px(px(controls::MD)).pb(px(controls::MD)).child(self.agents_block(&name, cx))))
    }

    /// The other computers, which Cursio reaches over ssh: the ones that are added, plus this Mac. A computer is one line; what there
    /// is to say of it is under the line when it is pressed.
    fn machine_list(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let mut rows: Vec<Div> = vec![self.this_mac_row(cx)];
        // From five computers the list has a field that narrows it (b3511); this Mac's own line is never narrowed away, and each line keeps its own number whatever place the list gives it.
        let typed = self.computers_filter_text(cx);
        for (ix, machine) in self.config.machines.iter().enumerate() {
            if super::computer_looks_rows::matches_filter(&typed, &machine.name, &machine.host) {
                rows.push(self.computer_row(ix, machine, window, cx));
            }
        }
        if rows.len() == 1 && !typed.is_empty() {
            rows.push(self.no_computer_matches());
        }
        // Where there is no computer but this one the card says what the list is for under this Mac's line (Rex Beta's list is a card of that kind). The card has no button of its own: the one
        // that adds a computer stands under the card (`machine_add`), as Rex Beta's `Add Remote Host...` does, and it opens the form where the button was.
        if self.config.machines.is_empty() {
            rows.push(self.no_computers_state());
        }
        let filter = self.computers_have_a_filter().then(|| self.computers_filter(window, cx));
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .children(filter)
            .child(named(self.list_card(rows), || "machine-list".to_string()))
    }

    /// What stands in the card under this Mac's line while it is the only computer: a small picture, one sentence, what a computer is for and a real address to type, in the state block's own words
    /// as the other places that are empty say theirs (`controls::state_block`). The button that adds one stands under the card (`machine_add`); there is none inside it.
    fn no_computers_state(&self) -> Div {
        let mono = SharedString::from(self.config.font.family.clone());
        let block = controls::state_block(controls::Phase::Empty, controls::Room::Page, tr!(NO_COMPUTERS), &self.theme)
            .icon(assets::SERVER)
            .example(NO_COMPUTERS_EXAMPLE, mono)
            .named("computers-empty");
        div().w_full().py(px(controls::MD)).child(block)
    }

    /// The names that ssh knows of one kind (`found`, the most of them), under the words that say where they come from (`words`), in the column of the field below them. Where they are few and short they are
    /// chips in a flow, left-aligned, so that a second line begins under the first; where they are many or long (`controls::choice_shape`) they are ONE select of the names that Cursio has not on its list yet.
    /// A name that it has is ticked and is not offered again, and the one that is typed in the field is lit. None where there is none to offer. A chip is `ssh-host-ALIAS` whichever the kind, the select is
    /// `select-NAME`.
    #[allow(clippy::too_many_arguments)]
    fn ssh_names_offered(
        &self,
        words: &'static str,
        color: Hsla,
        name: &'static str,
        found: crate::machines::Found,
        most: usize,
        used: &[(String, String)],
        typed: &str,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        use controls::choice_shape::{Asks, Shape, chip_width, flow_balanced, shape_for, ticked_chip_width};
        let theme = self.theme;
        let hosts: Vec<&crate::machines::SshHost> = self.ssh_hosts.iter().filter(|host| host.found == found).take(most).collect();
        if hosts.is_empty() {
            return None;
        }
        let aliases: Vec<SharedString> = hosts.iter().map(|host| SharedString::from(host.name.clone())).collect();
        let body = if shape_for(cx, Asks::Things, &aliases) == Shape::Select {
            let open: Vec<String> = hosts.iter().filter(|host| !host.is_used(used)).map(|host| host.name.clone()).collect();
            if open.is_empty() {
                return None;
            }
            let labels: Vec<SharedString> = open.iter().cloned().map(SharedString::from).collect();
            let lit = open.iter().position(|alias| typed.eq_ignore_ascii_case(alias));
            let this = cx.entity();
            let on_pick = move |at: usize, window: &mut Window, cx: &mut gpui_kit::App| {
                if let Some(alias) = open.get(at).cloned() {
                    this.update(cx, |this, cx| this.suggest_machine(&alias, window, cx));
                }
            };
            let select = controls::select(name, labels, lit, theme, on_pick).empty(tr!("Pick a host")).within(self.scroll.bounds()).stop(self.stop(name, cx));
            div().flex_none().child(select)
        } else {
            // A name that is ticked has the tick before it, and is that much wider. The chips wrap evenly in the room of the page (`flow_balanced`): six of them are three and three and not five and one.
            let widths: Vec<f32> = hosts.iter().map(|host| if host.is_used(used) { ticked_chip_width(cx, &host.name) } else { chip_width(cx, &host.name) }).collect();
            flow_balanced(&widths, self.page_line.get()).children(hosts.iter().map(|host| {
                let alias = host.name.clone();
                if host.is_used(used) {
                    return named(
                        controls::chip(SharedString::from(format!("ssh-used-{alias}")), SharedString::from(alias.clone()), theme).icon(assets::CHECK).selected(true),
                        move || format!("ssh-used-{alias}"),
                    )
                    .into_any_element();
                }
                let chosen = typed.eq_ignore_ascii_case(&alias);
                let pointed = alias.clone();
                let label = alias.clone();
                named(
                    widgets::chip(SharedString::from(format!("ssh-host-{alias}")), SharedString::from(alias.clone()), chosen, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.suggest_machine(&pointed, window, cx))),
                    move || format!("ssh-host-{label}"),
                )
                .into_any_element()
            }))
        };
        let words = div().flex_none().text_size(px(12.0)).line_height(px(SUGGESTION_LINE)).text_color(color).child(words);
        Some(div().flex_none().flex().flex_col().gap(px(SUGGESTION_GAP)).child(words).child(body))
    }

    /// What stands under the list of computers: the ONE button that adds one (Rex Beta's `Add Remote Host...` is the same) until it is pressed, and the form in its place after it. A computer
    /// that was just added and is being reached says how it goes under the button, where the form stood.
    fn machine_add(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let inside = if self.computers.adding { self.machine_form(window, cx) } else { self.machine_add_button(cx) };
        // The search lists this as a line of its own (`Item::Within`: it takes the page to the list that holds it), so the light that says where it went stands here.
        let gone_to = self.flash.as_ref().is_some_and(|flash| flash.page == self.page && flash.title == tr!("Add a computer"));
        if gone_to {
            div().flex_none().relative().child(self.wash(0.0, Form::Control.corner())).child(inside)
        } else {
            inside
        }
    }

    /// The button that opens the form, with how a computer that was just added is being reached under it.
    fn machine_add_button(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let steps = self.connecting.as_deref().and_then(|name| self.steps(name));
        let button = named(
            widgets::button("machine-add-open", tr!("Add a computer"), Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.machine_form_open(window, cx))),
            || "machine-add-open".to_string(),
        );
        // The button is a stop of the Tab key, under the rows of the list; the keyboard comes back to it when the form is put away.
        let place = self.stop("machine-add-open", cx);
        div().flex_none().flex().flex_col().gap(px(10.0)).child(div().flex().track_focus(&place).child(button)).when_some(steps, |column, steps| column.child(steps))
    }

    /// The form that adds a computer is opened, with the keyboard in the field of where ssh goes.
    pub(super) fn machine_form_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.computers.adding = true;
        let focus = self.machine_host.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The form is put away with what was typed in it, and the button is back under the list.
    pub(super) fn machine_form_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.computers.adding = false;
        self.computers.name_open = false;
        self.drop_candidate();
        self.machine_note = None;
        for field in [&self.machine_name, &self.machine_host] {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        window.focus(&self.stop("machine-add-open", cx), cx);
        cx.notify();
    }

    /// The form that adds a computer: where ssh goes, in one field, and the names that the ssh config gives. What it is called is made from where ssh goes (`machine_to_add`); the field of a
    /// name stands under it only where that name is taken, or one was typed.
    fn machine_form(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        // The computers that the person's ssh knows: the names its config gives, and under them, quieter, the ones that
        // ssh has been to (known_hosts). One that Cursio has on its list already is marked, and is not offered again.
        let used: Vec<(String, String)> = self.config.machines.iter().map(|one| (one.name.clone(), one.host.clone())).collect();
        let typed = self.machine_host.read(cx).text().trim().to_string();
        let suggestions = self.ssh_names_offered(tr!("From your ssh config"), theme.text_dim, "ssh-host", crate::machines::Found::Config, 10, &used, &typed, cx);
        // One row of names and not two: the hosts ssh has been to are offered only where the config names none.
        let config_names = self.ssh_hosts.iter().any(|host| host.found == crate::machines::Found::Config);
        let seen_before = if config_names {
            None
        } else {
            self.ssh_names_offered(tr!("Recent SSH hosts"), theme.text_faint, "ssh-recent", crate::machines::Found::KnownHosts, 8, &used, &typed, cx)
        };
        // Where the one that is named in the field goes, when its config says.
        let goes_to = self
            .ssh_hosts
            .iter()
            .find(|host| host.name.eq_ignore_ascii_case(&typed))
            .and_then(|host| host.detail())
            .map(|detail| format!("ssh goes to {detail}"));

        let steps = self.connecting.as_deref().and_then(|name| self.steps(name));
        let ready = !typed.is_empty();
        // The computer is asked before it is saved: while it is asked the press waits, and when it did not answer the person may ask again or add it as it is.
        let asked = self.candidate_shown(cx).map(|one| (one.phase.clone(), one.machine.clone()));
        let mut acts = vec![self.form_act("machine-cancel", tr!("Cancel"), form::Act::Reset, false, Self::machine_form_close, cx)];
        if matches!(asked, Some((Phase::Refused(_), _))) {
            acts.push(self.form_act("add-machine-anyway", tr!("Add anyway"), form::Act::Reset, false, Self::add_unchecked, cx));
        }
        let (label, live) = match &asked {
            Some((Phase::Asking, _)) => (tr!("Checking\u{2026}"), false),
            Some((Phase::Refused(_), _)) => (tr!("Try again"), ready),
            None => (tr!("Add"), ready),
        };
        acts.push(self.form_act("add-machine", label, form::Act::Use, live, Self::add_machine, cx));
        let asked = asked.map(|(phase, machine)| self.candidate_block(&phase, &machine, cx));
        let host = self.form_well("machine-host", &self.machine_host, false, acts, window, cx);
        let name_field = self.computers.name_open.then(|| self.form_well("machine-name", &self.machine_name, false, Vec::new(), window, cx));
        // A refusal stands next to the box it is about: the address's under the address, the name's under the name.
        let note = self.machine_note.clone();
        let about_name = note.as_deref() == Some(tr!(NAME_TAKEN));
        let (address_note, name_note) = if about_name { (None, note) } else { (note, None) };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .children(suggestions)
            .children(seen_before)
            .when_some(goes_to, |column, goes_to| {
                column.child(div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(goes_to)))
            })
            .child(host)
            // The row of a refusal is kept under the address, so that nothing moves when one comes.
            .child(named(self.note_under_field(address_note.map(SharedString::from)), || "machine-host-note".to_string()))
            .when_some(name_field, |column, field| column.child(field))
            .when_some(name_note, |column, note| {
                column.child(named(self.note_under_field(Some(SharedString::from(note))), || "machine-name-note".to_string()))
            })
            .when_some(steps, |column, steps| column.child(steps))
            .when_some(asked, |column, asked| column.child(asked))
    }

    /// The agents on a computer, and how each stands with Cursio there, with a
    /// button for what a click could do: Cursio there writes into the settings
    /// of an agent only when it is pressed, and keeps the file as it was.
    fn agents_block(&self, name: &str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let said = self.there_said.get(name);
        let busy = self.there_busy.as_ref().filter(|(machine, _)| machine == name).map(|(_, agent)| *agent);
        let mut block = div().ml(px(controls::LG)).mt(px(controls::HAIR)).flex_none().flex().flex_col().gap(px(controls::XS));
        // The sentence about `Set up` is for the list that has one: a computer that is being asked, or did not answer, has no such button to be told of.
        let about = div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(tr_f!(
            "Lets Cursio see when the agents on {name} work, wait or are done. Set up keeps the old file beside it.", name = name
        )));
        match self.there.get(name) {
            None | Some(There::Looking) => {
                block = block.child(controls::state_block(controls::Phase::Loading, controls::Room::Panel, tr_f!("Looking for agents on {name}\u{2026}", name = name), &theme));
            }
            Some(There::Unsaid(why)) => {
                let (again, mono) = (name.to_string(), SharedString::from(self.config.font.family.clone()));
                let retry = controls::Way::retry(
                    format!("there-try-again-{}", probe::slug(name, || "computer".to_string())),
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.look_there(&again, cx)),
                );
                block = block.child(
                    controls::StateBlock::failed(controls::Room::Panel, tr_f!("The agents on {name} did not answer", name = name), controls::Why::said(why, mono), retry, &theme)
                        .hint(tr!("Check that Cursio answers on that computer")),
                );
            }
            Some(There::Mute { older }) => {
                let again = name.to_string();
                let retry = controls::Way::retry(
                    format!("there-try-again-{}", probe::slug(name, || "computer".to_string())),
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.look_there(&again, cx)),
                );
                // Nothing that a program said is left to show, and a line in the window's own words under a title in the same words would say it twice: the title says what happened, the line what to do.
                let (title, next) = if *older {
                    (tr_f!("Cursio on {name} is older and cannot say what is set up", name = name), tr!("Update Cursio, then try again"))
                } else {
                    (tr_f!("The agents on {name} did not answer", name = name), tr!("Check that Cursio answers on that computer"))
                };
                block = block.child(controls::StateBlock::failed(controls::Room::Panel, title, controls::Why::plain(next), retry, &theme));
            }
            Some(There::Seen(entries)) => {
                block = block.child(about);
                let mut absent: Vec<&'static str> = Vec::new();
                for (ix, entry) in entries.iter().enumerate() {
                    if entry.standing == welcome::Standing::Absent {
                        absent.push(entry.agent.title());
                        continue;
                    }
                    block = block.child(self.agent_there_row(name, ix, entry, said, busy, cx));
                }
                // A computer with no agent on it says how to get one, and that Cursio puts none there by itself: the person does it, at a Terminal on that computer. The list of the agents that
                // are not found is the other computers' line; here it would only name every card.
                let none = has_no_agent(entries);
                if none {
                    block = block.child(div().pt(px(4.0)).text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(no_agent_there(name))));
                }
                if !absent.is_empty() && !none {
                    block = block.child(
                        div()
                            .pt(px(4.0))
                            .text_size(px(11.5))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(tr_f!("Not found on {}: {}", controls::Host::Computer(name).in_a_sentence(), absent.join(", ")))),
                    );
                }
            }
        }
        block
    }

    /// One agent on a computer: what it is, how it stands there, and the button.
    fn agent_there_row(
        &self,
        machine: &str,
        ix: usize,
        entry: &welcome::Entry,
        said: Option<&(welcome::Agent, Vec<String>, bool)>,
        busy: Option<welcome::Agent>,
        cx: &mut Context<Self>,
    ) -> Div {
        use welcome::Standing as How;
        let theme = self.theme;
        let agent = entry.agent;
        let (detail, color) = match &entry.standing {
            How::Absent => (String::new(), theme.text_dim),
            How::Open => (tr!("Not set up").to_string(), theme.text_dim),
            How::Some(have, all) => (tr_f!("Partly set up ({have} of {all})", have = have, all = all), theme.warn),
            How::Untrusted => (tr!("Set up, and Codex does not trust it yet").to_string(), theme.warn),
            How::Old => (tr!("An older Cursio\u{2019}s extension is there").to_string(), theme.warn),
            How::Done => (tr_f!("Set up in {}", entry.place), theme.ok),
            How::Itself => (tr!("Needs nothing: it says how it is by itself").to_string(), theme.ok),
            How::Trouble(problem) => (problem.clone(), theme.danger),
        };
        let working = busy == Some(agent);
        let (set_name, take_name) = (machine.to_string(), machine.to_string());
        let word = probe::slug(agent.title(), String::new);
        let button = if working {
            Some(div().text_size(px(12.0)).text_color(theme.text_dim).child(tr!("Working\u{2026}")).into_any_element())
        } else if entry.standing.can_set_up() {
            let slug = word.clone();
            Some(
                named(
                    widgets::button(("there-setup", ix), tr!("Set up"), Kind::Secondary, theme)
                        .disabled(busy.is_some())
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.change_there(&set_name, agent, false, cx))),
                    move || format!("there-setup-{slug}"),
                )
                .into_any_element(),
            )
        } else if entry.standing == welcome::Standing::Done {
            let slug = word.clone();
            Some(
                named(
                    widgets::button(("there-takeout", ix), tr!("Take out"), Kind::Quiet, theme)
                        .disabled(busy.is_some())
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.change_there(&take_name, agent, true, cx))),
                    move || format!("there-takeout-{slug}"),
                )
                .into_any_element(),
            )
        } else {
            None
        };
        let lines = said.filter(|(said_of, ..)| *said_of == agent);
        // Which program it is, by its logo, as in the welcome.
        let face = match crate::mark::auto_logo(agent.title()) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(crate::rail::monogram(agent.title())),
        };
        div()
            .flex_none()
            .py(px(4.0))
            .flex()
            .items_start()
            .gap(px(10.0))
            .child(
                div()
                    .pt(px(1.0))
                    .child(widgets::disc(22.0, crate::mark::auto_rgb(agent.title()), face, None, theme)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(crate::theme::medium())
                            .text_color(theme.text)
                            .child(agent.title()),
                    )
                    .child(div().text_size(px(12.0)).text_color(color).child(SharedString::from(detail)))
                    .when_some(lines, |column, (_, lines, bad)| {
                        column.children(lines.iter().map(|line| {
                            div()
                                .text_size(px(11.0))
                                .text_color(if *bad { theme.danger } else { theme.text_dim })
                                .child(SharedString::from(line.clone()))
                        }))
                    }),
            )
            .when_some(button, |row, button| row.child(button))
    }

    /// How far the steps of reaching a computer have come, in words.
    pub(super) fn progress(&self, name: &str) -> Option<Steps> {
        self.machine_named(name)?;
        Some(steps_of(self.standing.get(name)))
    }

    /// The steps of reaching a computer that was just added, each one as far
    /// as it has come: it answers over ssh, Cursio is there, and its tabs
    /// can be opened.
    fn steps(&self, name: &str) -> Option<Div> {
        Some(self.steps_div(self.progress(name)?))
    }

    /// The steps drawn: a badge and a few words for each.
    pub(super) fn steps_div(&self, steps: Steps) -> Div {
        let theme = self.theme;
        let Steps { marks, words } = steps;
        let steps: Vec<AnyElement> = marks
            .iter()
            .zip(words)
            .enumerate()
            .map(|(ix, (mark, word))| {
                let badge = div()
                    .size(px(20.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(Form::Round)
                    .text_size(px(11.0))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .map(|badge| match mark {
                        Mark::Done => badge.bg(theme.ok).child(glyph(assets::CHECK, controls::ICON_SMALL, theme.on_fill)),
                        Mark::Missing => badge.bg(theme.waiting).child(glyph(assets::ALERT, controls::ICON_SMALL, theme.on_fill)),
                        Mark::Failed => badge.bg(theme.danger).child(glyph(assets::CLOSE, controls::ICON_SMALL, theme.on_fill)),
                        Mark::Now => {
                            let now = design::primary(&theme);
                            badge.bg(now.fill).text_color(now.ink).child((ix + 1).to_string())
                        }
                        Mark::Todo => badge.tone(&theme, Tone::Sunken).text_color(theme.text_faint).child((ix + 1).to_string()),
                    });
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(badge)
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(crate::theme::medium())
                            .text_color(match mark {
                                Mark::Todo => theme.text_faint,
                                Mark::Now => theme.text,
                                Mark::Done => theme.text_dim,
                                Mark::Missing => theme.warn,
                                Mark::Failed => theme.danger,
                            })
                            .child(word),
                    )
                    .into_any_element()
            })
            .collect();
        named(
            div()
                .flex_none()
                .px(px(controls::MD))
                .flex()
                .flex_col()
                .gap(px(controls::SM))
                .child(div().flex().flex_wrap().items_center().gap(px(controls::LG)).children(steps)),
            || "machine-steps".to_string(),
        )
    }
}

/// How the steps of reaching a computer stand, for what is known of it: nothing yet, a question on its way, an answer, or a refusal and what it was about.
pub(super) fn steps_of(standing: Option<&Standing>) -> Steps {
    let steps = |marks: [Mark; 3], words: [&'static str; 3]| Steps { marks, words };
    match standing {
        None => steps([Mark::Todo; 3], [tr!("Reach it over ssh"), tr!("Look for Cursio there"), tr!("Open it as a tab")]),
        Some(Standing::Trying) => steps([Mark::Now, Mark::Todo, Mark::Todo], [tr!("Reaching it over ssh"), tr!("Look for Cursio there"), tr!("Open it as a tab")]),
        Some(Standing::Installing) => steps([Mark::Done, Mark::Now, Mark::Todo], [tr!("Reached over ssh"), tr!("Putting Cursio there"), tr!("Open it as a tab")]),
        Some(Standing::Reached(_)) => steps([Mark::Done, Mark::Done, Mark::Now], [tr!("Reached over ssh"), tr!("Cursio answers there"), tr!("Open it as a tab")]),
        Some(Standing::Failed(why)) if remote::is_missing(why) => {
            steps([Mark::Done, Mark::Missing, Mark::Todo], [tr!("Reached over ssh"), tr!("Cursio is not there yet"), tr!("Open it as a tab")])
        }
        Some(Standing::Failed(_)) => steps([Mark::Failed, Mark::Todo, Mark::Todo], [tr!("It did not answer over ssh"), tr!("Look for Cursio there"), tr!("Open it as a tab")]),
    }
}

/// The name of the last part of a path, with a slash or a backslash between its parts: a path of Windows is written with backslashes, and a name cut at slashes only was the whole path
/// on the card of a transfer (b3028). A backslash in the name of a file of a Unix is a letter there, and a file that a person moves is not named with one.
fn base_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(path)
}

/// What a person typed as the label of a forward, as it is kept: nothing typed is no label, and a long one is cut to 60 letters where a
/// whole cluster ends (a flag or a family of emoji at the end is kept whole or left out, never torn in two).
fn forward_label(typed: &str) -> Option<String> {
    (!typed.is_empty()).then(|| crate::graphemes::head(typed, 60).to_string())
}

#[cfg(test)]
mod base_name_tests;
#[cfg(test)]
mod no_agent_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod move_tests;
#[cfg(test)]
mod meter_tests;
#[cfg(test)]
mod check_tests;
#[cfg(test)]
mod job_tests;
#[cfg(test)]
mod reconnect_tests;
#[cfg(test)]
mod cut_off_tests;
#[cfg(test)]
mod tests {
    use super::{keeps_redrawing, says_how_it_stands, Standing};

    /// His A1152g, «как у Rex»: a computer that answers shows neither the dot nor the word; every other standing keeps both, and a computer that was disconnected too.
    #[test]
    fn a_line_says_how_it_stands_unless_the_computer_answers() {
        for reached in [Standing::Reached(None), Standing::Reached(Some("0.1.0".to_string()))] {
            assert!(!says_how_it_stands(false, Some(&reached)), "{reached:?}: a computer that answers is fine and says nothing");
            assert!(says_how_it_stands(true, Some(&reached)), "{reached:?}: a computer that was disconnected holds nothing, whatever it said when it was last asked");
        }
        for standing in [Standing::Trying, Standing::Installing, Standing::Failed("Connection refused".to_string())] {
            assert!(says_how_it_stands(false, Some(&standing)), "{standing:?}: it asks to be seen");
        }
        // A computer that was never asked is drawn as it was, with a quiet dot and its `Check`; so is one that was disconnected before it was ever asked.
        assert!(says_how_it_stands(false, None));
        assert!(says_how_it_stands(true, None));
    }

    #[test]
    fn the_computers_are_redrawn_while_a_block_is_open_or_something_runs_and_not_when_all_is_at_rest() {
        assert!(keeps_redrawing(true, 0, false), "a block is open: the state of a forward changes by itself");
        assert!(keeps_redrawing(false, 2, false), "an update runs");
        assert!(keeps_redrawing(false, 0, true), "a file is on its way");
        assert!(keeps_redrawing(true, 1, true));
        assert!(!keeps_redrawing(false, 0, false), "nothing is open and nothing runs: the loop ends");
    }
}
