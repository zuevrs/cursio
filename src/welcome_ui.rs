//! The welcome: shown once, when Cursio is first opened, again from the palette ("Set Up Agents"), and again from Settings, General. The card that Cursio opens by itself the first time (and the
//! one that Settings opens again) is THREE steps, `Agent`, `Folder` and `Review` (`folders_page`, `steps`); the one that the palette and the menu open keeps its one switch for every agent that
//! is here and its one Continue (`Choice::Everyone`).
//!
//! The first step asks ONE thing, which agent the first Thread is of. A mark for each agent that Cursio knows, with its name under it and one dot on it (lit where its program is here, amber
//! where the agent says it is signed out, quiet where it is not here), is a press that chooses that agent, by its id (`choosing`). Where exactly one agent is here and can be set up the card
//! chooses it in sight; with two or more nobody is chosen until the person chooses. One line under the marks says how the agent stands and what comes next, and nothing is written, fetched or
//! started on this step or the next: the folder is only SELECTED (the system's dialog gives one, and starts nothing).
//!
//! The review says, before any of it is done, what will be done for the chosen agent and for no other (`steps::changes_for`, `welcome::plan`): the lines that the Set up switch of Settings, Agents
//! would write, with the one switch that can leave them out. Its one button writes them once, with the code that the switch runs, puts the adapter of that agent on this computer, and ends the card
//! with `WelcomeEvent::Started`, which the window answers with `Workspace::start_first_thread`: an empty Thread with its field ready, in which no word is sent until the person writes. Skip and
//! Esc end the card on any step with nothing written, fetched or started, and Back keeps what was chosen. An agent that is not here, or cannot be run, keeps the review's button at "Check again";
//! one that has to sign in goes on (its own Thread asks), and is looked at again when the window comes back to the front.
//!
//! When something cannot be written the review stays, says which lines were done and which were not, and the next press goes on from there; a failure that comes again does not hold the person
//! back. What the programs of the agents say of themselves is asked in the background: the window never waits for one, and says nothing of how an agent stands until they have all answered.
//!
//! Cursio never installs anything, and never signs an agent in: both are the agent's own, and the person's.

use crate::assets;
use crate::controls;
use crate::design::{self, Shaped, Tone};
use crate::firstrun::{self, Found, Row};
use crate::probe::{self, named};
use crate::scale::px;
use crate::settings_ui::agents_page::{self, Places};
use crate::theme::Theme;
use crate::welcome::choice::{self, Choice};
use crate::welcome::folders;
use crate::welcome::plan::{self, Dot, Plan};
use crate::welcome::pointer;
use crate::welcome::stand::Stand;
use crate::welcome::Agent;
use crate::widgets::{self, Kind};
use futures::StreamExt as _;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, ClickEvent, Context, Div, EventEmitter, FocusHandle, Focusable, Hsla, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ParentElement, Render, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Task,
    Window, div,
};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

// These tests run in GPUI's test context, which the kit has only with its test support: the offscreen shape.
#[cfg(all(test, feature = "offscreen"))]
mod window_tests;

// Which agent the first run is for: the press on a mark, what Continue would change for the choice, and what stands under the marks.
mod choosing;
use choosing::Under;

// The second page of the first run: the folders that the agents have worked in.
mod folders_page;
use folders_page::{Folders, Step};
// The folders that the person's editors list as recent, for the page of folders: read when the row that asks is pressed, and never before.
mod editors;
#[cfg(test)]
mod editors_tests;

mod steps;
mod progress;
use progress::Partial;

/// When a failure was put in front of the person, and what the Continue that answers it does with a click. A double click on Continue
/// that fails the first time would otherwise try again, and go on, in the same gesture, before a word of why can have been read. The
/// answer therefore takes no click for a moment after it is shown, and none that is a repeat of a click within one gesture (a double
/// click's second).
#[derive(Clone, Copy, Debug, Default)]
struct Settling(Option<Instant>);

impl Settling {
    /// How long after it is shown the answer takes no click.
    const FOR: Duration = Duration::from_millis(600);

    /// The failure is put in front of the person now.
    fn begin(&mut self, now: Instant) {
        self.0 = Some(now);
    }

    /// Whether a click at `now` is an answer to it. `clicks` is the place of the click in its gesture: 1 for a single click, 2
    /// for the second of a double click.
    fn takes(&self, now: Instant, clicks: usize) -> bool {
        clicks <= 1 && self.0.is_none_or(|at| now.saturating_duration_since(at) >= Self::FOR)
    }
}

/// What the welcome asks of the window.
pub enum WelcomeEvent {
    /// It was read, and the first tab is what the window shows: it is not to be shown again by itself. Nothing was set up.
    Done,
    /// Continue was pressed. `told` is the one quiet line that says what was set up and where it is undone (none when nothing was done and
    /// nothing failed), and `note` says that an agent that takes the note at the start of a session was set up, so that the note is to be
    /// turned on in the settings.
    Continued { told: Option<String>, note: bool },
    /// The review's button was pressed, and the folder that it names is where the person starts. `agent` is the one that was chosen: its Thread is opened in that folder
    /// (`Workspace::start_first_thread`) and no other agent's. With nobody chosen the folder is opened as Open Folder does it (`Workspace::start_in_folder`). In both the first tab goes only if
    /// nothing was done in it, and a tab or pane that was in use stays. `told` and `note` are what `Continued` says.
    Started { folder: std::path::PathBuf, agent: Option<Agent>, told: Option<String>, note: bool },
    /// The words `Settings, Agents` of a line of the card were pressed: the window opens that page of Settings, with every agent that Cursio knows of on it, and the card stays where it is
    /// for Continue to end.
    Agents,
}

impl EventEmitter<WelcomeEvent> for WelcomeView {}

/// How wide the card is: the marks of thirteen agents stand in two rows of it.
const WIDTH: f32 = 560.0;

/// The room of one agent's mark: the tile, its name under it and a little air. Seven of them stand in a row of the card.
const CELL: f32 = 72.0;

/// How big the tile of an agent is.
const MARK: f32 = 36.0;

/// How big an agent's name under its mark is.
const NAME: f32 = 11.5;

/// A window lower than this is short: the card is given a smaller head and foot and less between its parts, and takes what is left between two small margins.
const SHORT: f32 = 540.0;

/// How much of an agent's tile is left where the agent is not installed: half, as the reference's disabled rows and fields are (its Palette and InputGroup `disabled`).
const NOT_HERE_FADE: f32 = 0.5;

/// How big the library's switch is drawn, in points.
const SWITCH: (f32, f32) = (36.0, 20.0);

/// What the line under the marks says while the programs are still being asked: nothing is said of how an agent stands before they have
/// answered, or of there being none.
const LOOKING: &str = tr_const!("Looking for your agents");

/// The least time that line stays once the card has asked. A machine that answers in a tenth of a second would show it for a tenth of a second, which is a flicker and not a
/// line that was read; Cursor keeps its loading step for 1500 ms and its scan of the apps for 750, so that the step is seen. Ours is a line on the card and not a step of its own, and
/// a person who has nothing to wait for should not wait, so it is held for 400 ms from the ask, which is long enough to be read as a state and short enough not to be felt as a wait.
/// Programs that take longer than that are not made to wait at all.
const LOOKING_LEAST: Duration = Duration::from_millis(400);

/// How many marks a row of the card holds in a window `viewport` points wide: the card is `WIDTH` and no wider than 94 % of the window, its border and the margins of the body come off, and each
/// mark has `CELL`. A row that is counted a little short only leaves room at its end; one counted too long would run out of the card, so the border is taken off in full. One at the least.
fn marks_per_row(viewport: f32) -> usize {
    let inside = WIDTH.min(0.94 * viewport) - 2.0 - 2.0 * controls::XL;
    ((inside / CELL).floor().max(1.0)) as usize
}

/// The number of marks in each row when `count` marks go into rows of `per_row` at the most: as few rows as that takes, and the marks shared out between them as evenly as they go, the longer rows
/// first. Thirteen marks in rows of six were 6, 6 and 1, with the last agent alone under the others; they are 5, 4 and 4.
fn row_sizes(count: usize, per_row: usize) -> Vec<usize> {
    if count == 0 {
        return Vec::new();
    }
    let rows = count.div_ceil(per_row.max(1));
    (0..rows).map(|row| count / rows + usize::from(row < count % rows)).collect()
}

/// How far to take the body up so that the first line of why Continue was refused is whole in the first view, or None where it is already. `line` and `view` are the top and the foot of the
/// line as the last frame laid it out (before any scroll) and of the body; `taken` is how far the body is taken up now (never above 0) and `fade` how high the fades over its edges are. The line
/// is taken up until its end is clear of the fade at the foot (a line that ends in it reads as cut off); where the view is too low to clear both fades, its start is kept clear of the one
/// at the top and the end is let into the fade.
fn offset_for_why(line: (f32, f32), view: (f32, f32), taken: f32, fade: f32) -> Option<f32> {
    let end_clear = (view.1 - fade) - line.1;
    let start_clear = (view.0 + fade) - line.0;
    let mut up = taken.min(end_clear);
    if start_clear < 0.0 {
        up = up.max(start_clear);
    }
    (up < taken - 0.5).then_some(up)
}

/// The words with their last two held together by a no-break space, so that a window too narrow for one line breaks before the pair and does not leave the last word alone on a line.
fn no_widow(text: &str) -> SharedString {
    match text.rfind(' ') {
        Some(at) => SharedString::from(format!("{}\u{a0}{}", &text[..at], &text[at + 1..])),
        None => SharedString::from(text.to_string()),
    }
}

/// How much longer the line is kept when the programs have answered `asked_for` after the card asked, if it stays `least` at the least: nothing once that has passed.
fn kept_for(asked_for: Duration, least: Duration) -> Duration {
    least.saturating_sub(asked_for)
}

/// The least that line stays for this run: `LOOKING_LEAST`, and nothing where nothing is shown to a person's eye (a scripted run takes its pictures of how things end, and a picture
/// that is kept still has no line to hold). A test that wants the line kept says so on its card (`looking_least`); the cards of the others are told at once, as they were.
fn looking_least() -> Duration {
    if cfg!(test) || !widgets::fades() { Duration::ZERO } else { LOOKING_LEAST }
}

/// How long the card leaves between one look at the Mac and the next, so that a window that is switched to and from again and again does not ask the person's shell each time.
const LOOK_AGAIN_AFTER: Duration = Duration::from_secs(5);

/// Whether coming back to the window is a reason to look at the Mac again: an agent that is not here may have been put in meanwhile (one that is here cannot have come), or the chosen agent that is
/// here has to be seen again (it was signed out, or could not be run, and the person may have mended that elsewhere), or an agent is here by the file that the person said, which may have been
/// moved or taken away (the look at it is one `stat`); the programs are not being asked now, and the last look was not a moment ago.
fn worth_another_look(rows: &[Row], asking: bool, since: Duration, chosen_to_see_again: bool) -> bool {
    !asking && since >= LOOK_AGAIN_AFTER && (chosen_to_see_again || rows.iter().any(|row| !row.here || row.probe == firstrun::Probe::NotAsked))
}

/// What a look at the Mac made now (`now`) changes in the rows (`firstrun::take_in`): an agent that came, or is at another file, takes its row from the look; the row of an agent whose program
/// the person said follows the look whichever way it moved; no other row changes.
#[cfg(all(test, feature = "offscreen"))]
fn come_in(rows: &mut [Row], now: Vec<Row>) {
    plan::review::refresh(rows, now, None);
}

/// What the quick look waits for before it begins: nothing, and a test that holds it (`hold_the_look`) presses a key in the moment between the window's coming back and the Mac's answer, which
/// is otherwise a few thousandths of a second that nothing can be done in on purpose.
#[cfg(not(all(test, feature = "offscreen")))]
fn the_look_may_begin() -> std::future::Ready<()> {
    std::future::ready(())
}

// The barrier that the next look of this test's thread waits at, until the test lets go of it (`hold_the_look`).
#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    static LOOK_HELD: std::cell::RefCell<Option<futures::channel::oneshot::Receiver<()>>> = const { std::cell::RefCell::new(None) };
}

/// The next quick look of this thread waits until the sender that is given has sent, or has been dropped. The look takes the barrier when it begins, so it is set before the window comes back.
#[cfg(all(test, feature = "offscreen"))]
fn hold_the_look() -> futures::channel::oneshot::Sender<()> {
    let (let_go, held) = futures::channel::oneshot::channel();
    LOOK_HELD.with(|barrier| *barrier.borrow_mut() = Some(held));
    let_go
}

#[cfg(all(test, feature = "offscreen"))]
fn the_look_may_begin() -> impl std::future::Future<Output = ()> {
    let held = LOOK_HELD.with(|barrier| barrier.borrow_mut().take());
    async move {
        if let Some(held) = held {
            let _ = held.await;
        }
    }
}

/// The quick look at the programs of this Mac (`firstrun::rows`, with the lines that the person said for the programs of some agents), or the agents that a test said it has.
fn quick_look(programs: &BTreeMap<String, String>) -> Vec<Row> {
    #[cfg(all(test, feature = "offscreen"))]
    if let Some(rows) = STAND_INS.with(|stand_ins| stand_ins.borrow().clone()) {
        return rows;
    }
    firstrun::rows(programs)
}

/// What a mark shows of an agent: its logo, or its two letters where it has none.
fn face_of(title: &str) -> widgets::Face {
    match crate::mark::auto_logo(title) {
        Some(path) => widgets::Face::Logo(path),
        None => widgets::Face::Initials(crate::rail::monogram(title)),
    }
}

/// The mark of one agent, `size` points square, as the rows of Settings, Agents draw it: its logo on a tile of its own colour, and one dot at the corner that says how it stands (green when it
/// is ready, amber for one step, a sign-in or an update, red when its Check failed; none when it is only found, for a dot is what Cursio knows and nothing says of a found agent whether it is signed
/// in). An agent that is not installed is its own tile faded on the ground it stands on (half of it, as the reference fades what is not available), with a grey dot that is not faded. `None` is no
/// dot yet: the programs are still being asked. The first screen draws its own marks (`WelcomeView::cell`).
pub(crate) fn agent_tile(theme: Theme, title: &str, size: f32, stand: Option<Stand>) -> Div {
    let face = face_of(title);
    if stand == Some(Stand::NotInstalled) {
        return div()
            .relative()
            .size(px(size))
            .flex_none()
            .child(widgets::brand_tile(size, crate::mark::auto_rgb(title), face, None, theme).opacity(NOT_HERE_FADE))
            .child(widgets::dot(theme.text_faint, 6.0).absolute().top(px(-2.0)).right(px(-2.0)));
    }
    let ring = match stand {
        Some(Stand::Ready) => Some(theme.ok),
        Some(Stand::OneStep | Stand::SignIn | Stand::Update) => Some(theme.warn),
        Some(Stand::Failed) => Some(theme.danger),
        Some(Stand::Found | Stand::Seen | Stand::NotInstalled) | None => None,
    };
    widgets::brand_tile(size, crate::mark::auto_rgb(title), face, ring, theme)
}

/// Whether there is more of a body that scrolls above and below what it shows, from where it stands: how far it was taken up (an
/// offset is never above 0) and how far it can go.
fn edges_of(offset: f32, most: f32) -> (bool, bool) {
    let at = -offset;
    (at > 1.0, most - at > 1.0)
}

/// How high the fade over an edge of the body is. Where the body goes on, a row that the edge cuts dissolves over this much of it, so that it is seen to go on and not to end at a
/// line (Rex Beta's scroll edges fade over 40 points).
const FADE: f32 = 40.0;

/// How many bands the fade is painted in. A gradient has two colours, so the curve of `fade_left` is drawn as bands that are each a straight piece of it; they are `FADE / FADE_BANDS`
/// points high, a whole number of points, so that no two of them leave a seam.
const FADE_BANDS: usize = 8;

/// How much of the card's own colour is left at `along` the fade, from 0 at the edge of the body, where the colour is whole, to 1 where it is gone. A straight line from the colour to
/// nothing shows where it starts and where it ends (the eye is caught on the two corners of a ramp); a smooth curve through the same two points has neither, and the fade has no
/// edge of its own to see.
fn fade_left(along: f32) -> f32 {
    let t = along.clamp(0.0, 1.0);
    1.0 - t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Fades over the top and the foot of the body where it goes on, from the card's own colour to nothing, so that a row that the edge cuts is seen to go on and not to end there. They are
/// painted after the body is laid out, in the frame that laid it out: what a view reads of a scroll when it is built is the last frame's, and a click that makes the body longer would
/// show no fade until the next thing moved. `seen` keeps what was drawn, for `describe`.
fn edge_fades(scroll: ScrollHandle, card: Hsla, seen: Rc<Cell<Option<(bool, bool)>>>) -> AnyElement {
    gpui_kit::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (above, below) = edges_of(f32::from(scroll.offset().y), f32::from(scroll.max_offset().y));
            seen.set(Some((above, below)));
            // A body that is lower than the two fades together gives each of them half of it.
            let high = px(FADE).min(bounds.size.height / 2.0);
            let band = high / FADE_BANDS as f32;
            let ink = |left: f32| Hsla { a: card.a * left, ..card };
            let fade = |from: f32, to: f32| {
                gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(ink(from), 0.0), gpui_kit::linear_color_stop(ink(to), 1.0))
            };
            for ix in 0..FADE_BANDS {
                // Where this band begins and ends along the fade, from the edge.
                let (near, far) = (fade_left(ix as f32 / FADE_BANDS as f32), fade_left((ix + 1) as f32 / FADE_BANDS as f32));
                if above {
                    let origin = gpui_kit::point(bounds.origin.x, bounds.origin.y + band * ix as f32);
                    window.paint_quad(gpui_kit::fill(gpui_kit::Bounds::new(origin, gpui_kit::size(bounds.size.width, band)), fade(near, far)));
                }
                if below {
                    let origin = gpui_kit::point(bounds.origin.x, bounds.bottom() - band * (ix + 1) as f32);
                    window.paint_quad(gpui_kit::fill(gpui_kit::Bounds::new(origin, gpui_kit::size(bounds.size.width, band)), fade(far, near)));
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The end of a long path, the part that says where it is: `…/projects/cursio`.
pub(crate) fn tail(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    format!("\u{2026}{}", crate::graphemes::tail(text, most.saturating_sub(1)))
}

/// Why the writing for one agent failed, as the words that follow the colon of the sentence a person reads: the first of the lines that the writing gave, with the agent's name
/// not said twice, the name of the program that said it left off (the line is the command line's) and the number of the system's error
/// left off (the words before it say the same). Where the writing gave no line, the words say that the settings could not be written.
fn cause_of(agent: Agent, lines: &[String]) -> String {
    let title = agent.title();
    let first = lines.first().map(String::as_str).unwrap_or(tr!("its settings could not be written"));
    let first = first.strip_prefix("cursio: ").unwrap_or(first);
    let cause = first.strip_prefix(&format!("{title}: ")).unwrap_or(first);
    let cause = cause.strip_prefix("cursio: ").unwrap_or(cause);
    let cause = cause.find(" (os error").map_or(cause, |at| &cause[..at]);
    cause.trim().trim_end_matches('.').to_string()
}

/// The sentence for the agents that could not be set up for ONE reason: an agent alone is named, and several are named together (`plan::names`: three by their names, more by their
/// number), so that a reason that the folders of all of them share (a home that cannot be written to) is said once and not once for each.
fn failure_said(agents: &[Agent], cause: &str) -> String {
    match agents {
        [one] => tr_f!("{title} could not be set up: {cause}.", title = one.title(), cause = cause),
        _ => tr_f!("{names} could not be set up: {cause}.", names = plan::names(agents), cause = cause),
    }
}

/// What went wrong with one agent, as a sentence a person can use (`cause_of`, said with its name): the one-agent form that the tests say it by, the window gathers the agents of one reason (`by_cause`).
#[cfg(test)]
fn why_not(agent: Agent, lines: &[String]) -> String {
    failure_said(&[agent], &cause_of(agent, lines))
}

/// The agents that failed, gathered by the reason they gave, in the order each reason first came: one entry for each reason, with the agents it is the reason of.
fn by_cause(failed: &[(Agent, String)]) -> Vec<(Vec<Agent>, String)> {
    let mut groups: Vec<(Vec<Agent>, String)> = Vec::new();
    for (agent, cause) in failed {
        match groups.iter_mut().find(|(_, said)| said == cause) {
            Some((agents, _)) => agents.push(*agent),
            None => groups.push((vec![*agent], cause.clone())),
        }
    }
    groups
}

/// What the welcome shows of this Mac, looked at once when it opens: the agents and how each stands, and where their folders are (none:
/// this Mac as it is; a test gives a folder of its own, so that nothing of a real agent is touched).
struct Facts {
    rows: Vec<Row>,
    places: Option<Places>,
}

impl Facts {
    fn here(programs: &BTreeMap<String, String>) -> Facts {
        Facts { rows: firstrun::rows(programs), places: None }
    }
}

pub struct WelcomeView {
    focus: FocusHandle,
    /// The switch, as a stop of the Tab key: Space and Enter flip it while it has the keyboard.
    switch_focus: FocusHandle,
    /// The words `Settings, Agents` of the one line under the marks (or under the switch), as a stop of the Tab key between the switch and Continue: Enter and Space press them. Only one
    /// such line stands on the screen at a time, so one handle is all there is.
    agents_focus: FocusHandle,
    /// Continue, the last stop of the Tab key: it is the button's own handle, kept here so that the walk of Tab is a thing a test can read. Enter and Space press it
    /// while it has the keyboard, as they press any button.
    next_focus: FocusHandle,
    theme: Theme,
    /// The agents, as they stand: where each is and what it said of itself.
    rows: Vec<Row>,
    /// The one switch: whether Continue sets up the agents that are here.
    on: bool,
    /// Which agent the first run is for (`welcome::choice`): nobody until the card chooses the one agent that can be set up (`choosing::auto_choose`) or the person presses a mark, then that
    /// agent, by its id. Continue sets up and fetches for it and for no other.
    choice: Choice,
    /// Whether the person has pressed a mark, to choose or to let go: what they did is never changed by the card.
    by_person: bool,
    /// What Continue would change for the choice and the switch as they stand, read from the dry runs of the writers when the choice, the switch or the rows move and not in each frame
    /// (`choosing::refresh_plan`).
    planned: Vec<choice::Changes<agents_page::PutIn>>,
    /// The file metadata for the last dry run, including edits that leave its line counts unchanged.
    reviewed_files: Vec<Option<(u64, std::time::SystemTime)>>,
    /// The marks as stops of the Tab key, one for each row in the order of the rows.
    mark_stops: Vec<FocusHandle>,
    /// Whether the card has told the window that it is over (`end`): a second press of Continue or a key that repeats is nobody's after that, until the window says it could not end the
    /// card (`fail`).
    ended: bool,
    /// The agents that Continue has set up.
    done: Vec<Agent>,
    /// The agents that it could not set up, and the reason each gave (`cause_of`); the red lines say each reason once (`by_cause`).
    failed: Vec<(Agent, String)>,
    /// Whether Continue has put a failure in front of the person once: the next Continue goes on whatever it finds.
    tried: bool,
    /// When that was done: the next Continue is not a part of the click that made it (see `Settling`).
    settling: Settling,
    /// What went wrong with something that is not an agent's folder (the settings could not be saved), until the next Continue.
    trouble: Option<String>,
    /// Whether the programs are still being asked, or have answered and the line that says so is being kept (`LOOKING_LEAST`).
    asking: bool,
    _asking: Option<Task<()>>,
    /// Whether Continue was pressed while the programs were still being asked: the press is kept, and runs when they have answered (`heard`), for what it sets up is what they said.
    continue_when_heard: bool,
    /// Whether the window came back to the front while the programs were being asked: a look is not begun while one goes on, and what the person did meanwhile (put an agent in, mended a path)
    /// is looked at when the answers are in (`finish_asking`) and not lost.
    returned_while_asking: bool,
    /// The program that the person said for each agent (`[agent_program]`, by the agent's key): an agent that has a line is here by the file of the line and by no other, and the line is never run
    /// while the card looks (`firstrun::rows`). What Settings changes is told by `programs_said`.
    programs: BTreeMap<String, String>,
    /// Whether Settings changed those lines while the programs were being asked: the agents are looked at again with the lines that stand when the answers are in (`finish_asking`).
    programs_moved_while_asking: bool,
    /// When the programs were asked last (`ask`).
    asked_at: Instant,
    /// How long the line that says so stays at the least, from then (`looking_least`).
    looking_least: Duration,
    /// The wait that keeps the line after the programs have answered, until it is time to take it away.
    _holding: Option<Task<()>>,
    /// The look at the Mac that was begun when the window came to the front again (`back_in_front`).
    _again: Option<Task<()>>,
    /// Where the agents' folders are, for what Continue writes (none: this Mac as it is).
    places: Option<Places>,
    scroll: ScrollHandle,
    /// Whether the body had more above and below what it showed, when it was last drawn: what the fades at its edges say (none yet).
    edges_seen: Rc<Cell<Option<(bool, bool)>>>,
    /// Whether the window of the last frame was short (see `SHORT`).
    short: bool,
    /// Frames to go before the first line of why Continue was refused is brought into view (`render`): the lines are new children of the body and the card grows to take them, so the place
    /// they are given is read from a frame that has drawn them.
    bring_why: u8,
    /// The second step, of folders: what the history of the agents named, and which step is shown (`folders_page`).
    folders: Folders,
    /// Whether the person opened the first run again from Settings, which is not their first: Skip says nothing of it.
    reopened: bool,
    /// What an apply that stopped halfway left: which lines were done and which not (`progress::partial_of`).
    partial: Option<Partial>,
    /// Whether the plan that is read at the press is not the one the review showed: it is shown now, and the next press is the word on it.
    review_changed: bool,
    review_details: bool,
    /// The card takes the keyboard in the next frame that is drawn: a step came whose own stop is gone.
    focus_card: bool,
}

// A test of the window that opens the card gives it the agents it is to show: what is looked at is not this Mac, and no program is asked.
#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    static STAND_INS: std::cell::RefCell<Option<Vec<Row>>> = const { std::cell::RefCell::new(None) };
}

/// The agents that the next cards of this test show in place of this Mac's (`WelcomeView::new`), until the thread's test ends.
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn stand_in_agents(rows: Vec<Row>) {
    STAND_INS.with(|stand_ins| *stand_ins.borrow_mut() = Some(rows));
}

// What the cards of this thread asked `adapters::install_in_background` for, by the cards' keys: the call itself reaches for nothing in a test, so a test reads this.
#[cfg(test)]
thread_local! {
    static FETCHED: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Starts the look at the programs: threads that tell what they found as they find it (`firstrun::probe_in_background`). A card of a test
/// that said what it shows (`stand_in_agents`) looks at nothing, runs no program (not even a stand-in) and starts no thread: a thread that
/// tells the card while the test's window has parked wakes its task from a thread that is not the test's, which GPUI's test scheduler
/// refuses ("Detected activity on thread None ... Your test is not deterministic": once in a group of 512 tests, and in 8 of 72 runs of
/// a test of the window that opened the card when six of them ran at once; b336). The look is over at once and is told from the thread that asked.
fn look(rows: &[Row], tell: impl Fn(Found) + Send + Sync + 'static) {
    if stood_in() {
        // A test may hold what a look would tell (`hold_answers`), to tell it later, or after a newer look has begun.
        #[cfg(all(test, feature = "offscreen"))]
        let tell = if HELD_ANSWERS.with(|held| held.borrow().is_some()) {
            HELD_ANSWERS.with(|held| held.borrow_mut().get_or_insert_with(Vec::new).push(Box::new(tell)));
            return;
        } else {
            tell
        };
        tell(Found::Done);
        return;
    }
    firstrun::probe_in_background(rows, tell);
}

// What the looks of this test's thread would tell, kept instead of told while the test holds them (`hold_answers`).
#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    static HELD_ANSWERS: std::cell::RefCell<Option<Vec<Box<dyn Fn(Found) + Send + Sync>>>> = const { std::cell::RefCell::new(None) };
}

/// From now the looks of this test's thread tell nothing: each keeps what it would tell with (`held_answers`), so that a test says what a look found, in the order it likes, or after a newer look has begun.
#[cfg(all(test, feature = "offscreen"))]
fn hold_answers() {
    HELD_ANSWERS.with(|held| *held.borrow_mut() = Some(Vec::new()));
}

/// What the looks that began since `hold_answers` would tell with, oldest first. The looks tell as they did from here on.
#[cfg(all(test, feature = "offscreen"))]
fn held_answers() -> Vec<Box<dyn Fn(Found) + Send + Sync>> {
    HELD_ANSWERS.with(|held| held.borrow_mut().take().unwrap_or_default())
}

/// Whether the cards of this thread are the ones of a test that gave the agents they show.
#[cfg(all(test, feature = "offscreen"))]
fn stood_in() -> bool {
    STAND_INS.with(|stand_ins| stand_ins.borrow().is_some())
}

#[cfg(not(all(test, feature = "offscreen")))]
fn stood_in() -> bool {
    false
}

/// Puts the adapters of the agents of this plan on this computer in the background (`adapters::install_in_background`: nothing is told or waited for, and a test and a scripted window
/// never reach for the network). What Continue does, for the plan it has just written by, and what Esc does (b4749), for the plan the choice leaves to it (`Choice::escape_plan`). A
/// fetch that goes on is joined and one that is done is not made again, so a second press asks for the same adapters and starts nothing twice.
fn fetch_adapters(plan: &Plan) {
    for name in plan.adapters() {
        #[cfg(test)]
        FETCHED.with(|fetched| fetched.borrow_mut().push(name));
        crate::adapters::install_in_background(name);
    }
}

impl WelcomeView {
    /// The welcome over this Mac as it is. `programs` are the lines that the person said for the programs of some agents (`[agent_program]`): the agents that have one are shown by the file of the line.
    pub fn new(theme: Theme, programs: BTreeMap<String, String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        #[cfg(all(test, feature = "offscreen"))]
        if let Some(rows) = STAND_INS.with(|stand_ins| stand_ins.borrow().clone()) {
            let mut view = Self::with(theme, Facts { rows, places: None }, window, cx);
            view.programs = programs;
            return view;
        }
        let mut facts = Facts::here(&programs);
        plan::review::reopen(&mut facts.rows, firstrun::forget);
        let mut view = Self::with(theme, facts, window, cx);
        view.programs = programs;
        view.ask(cx);
        view
    }

    /// The welcome over the facts it is given: nothing of this Mac is looked at, and no program is asked (a test gives its own).
    fn with(theme: Theme, facts: Facts, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mark_stops = facts.rows.iter().map(|_| cx.focus_handle().tab_stop(true)).collect();
        let mut view = WelcomeView {
            focus: cx.focus_handle(),
            switch_focus: cx.focus_handle().tab_stop(true),
            agents_focus: cx.focus_handle().tab_stop(true),
            next_focus: cx.focus_handle(),
            theme,
            rows: facts.rows,
            on: true,
            choice: Choice::default(),
            by_person: false,
            planned: Vec::new(),
            reviewed_files: Vec::new(),
            mark_stops,
            ended: false,
            done: Vec::new(),
            failed: Vec::new(),
            tried: false,
            settling: Settling::default(),
            trouble: None,
            asking: false,
            _asking: None,
            continue_when_heard: false,
            returned_while_asking: false,
            programs: BTreeMap::new(),
            programs_moved_while_asking: false,
            asked_at: Instant::now(),
            looking_least: looking_least(),
            _holding: None,
            _again: None,
            places: facts.places,
            scroll: ScrollHandle::new(),
            edges_seen: Rc::new(Cell::new(None)),
            short: false,
            bring_why: 0,
            folders: Folders::new(),
            reopened: false,
            partial: None,
            review_changed: false,
            review_details: false,
            focus_card: false,
        };
        view.auto_choose();
        view.refresh_plan();
        window.focus(&view.focus, cx);
        // Back from a terminal or a browser, where an agent may have been put in from the link of its row, the Mac is looked at again. A card is given its facts and looks at nothing until then
        // (`worth_another_look`), so a test that opens one over its own rows is moved by the window's coming back as a person's card is.
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.back_in_front(cx);
            }
        })
        .detach();
        view
    }

    /// Something said that a setting could not be saved (the file could not be written, or was not as it should be). The screen stays, and
    /// the next Continue goes on without that setting once the line has been read (see `Settling`).
    pub fn fail(&mut self, problem: String, cx: &mut Context<Self>) {
        self.ended = false;
        self.trouble = Some(problem);
        self.settling.begin(Instant::now());
        self.bring_why = 2;
        cx.notify();
    }

    /// Asks the programs what they say of themselves, in the background: what comes is taken in as it comes.
    fn ask(&mut self, cx: &mut Context<Self>) {
        let (tell, mut told) = futures::channel::mpsc::unbounded();
        look(&self.rows, move |found| {
            let _ = tell.unbounded_send(found);
        });
        self.asking = true;
        self.asked_at = Instant::now();
        self._holding = None;
        self._asking = Some(cx.spawn(async move |this, cx| {
            while let Some(found) = told.next().await {
                let last = found == Found::Done;
                if this.update(cx, |this, cx| this.heard(found, cx)).is_err() || last {
                    break;
                }
            }
        }));
    }

    /// What a program said of itself. The rows stay where they are.
    fn heard(&mut self, found: Found, cx: &mut Context<Self>) {
        match found {
            Found::Probed(agent, probe) => {
                plan::review::answer(&mut self.rows, agent, probe);
            }
            Found::ByShell(agent) => {
                if let Some(row) = self.rows.iter_mut().find(|row| row.agent == agent && row.probe != firstrun::Probe::NotAsked) {
                    row.here = true;
                }
            }
            Found::Done => {
                let kept = kept_for(self.asked_at.elapsed(), self.looking_least);
                if kept.is_zero() {
                    self.finish_asking(cx);
                } else {
                    // The answers are in and the card keeps saying that it is looking until the line has been there long enough to be read.
                    self._holding = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(kept).await;
                        let _ = this.update(cx, |this, cx| this.finish_asking(cx));
                    }));
                }
            }
        }
        cx.notify();
    }

    /// The programs have answered and the line that says they are being asked is gone: the card chooses the one agent that can be set up if the person has not chosen (`choosing::auto_choose`),
    /// and a Continue that was pressed meanwhile is answered now, with what they said (`press_continue`), unless the agent that is chosen is still not here: that Continue goes on waiting.
    fn finish_asking(&mut self, cx: &mut Context<Self>) {
        self.asking = false;
        self.auto_choose();
        self.refresh_plan();
        if self.folders.on_review() {
            self.settling.begin(Instant::now());
        }
        // Settings changed the lines of the programs while they were being asked: the look at the Mac is the one that follows now, whatever the time since the last (`programs_said`). It
        // is the look that the window's return would have asked for too, so the return that waits is answered with it.
        if std::mem::take(&mut self.programs_moved_while_asking) {
            self.returned_while_asking = false;
            self.look_again(cx);
        }
        // The window came back to the front while the programs were being asked: it is looked at now, when there is anything that could have changed (`worth_another_look`). A look that begins keeps a
        // Continue waiting, as the first one does.
        if std::mem::take(&mut self.returned_while_asking) {
            self.back_in_front(cx);
        }
        if self.continue_when_heard && !self.asking {
            if self.wizard() {
                self.continue_when_heard = false;
                self.leave_agent_step(cx);
            } else if !self.holds_continue() {
                self.continue_when_heard = false;
                self.continue_now(cx);
            }
        }
        cx.notify();
    }

    /// The window is in front again. The person may have gone to a terminal or a browser to put an agent in from the link of its row, and the rows say what the Mac had when the card opened: the Mac
    /// is looked at again, off the thread that draws, and the programs are asked again, so that an agent that came is found and the card does not go on saying that it is not here.
    fn back_in_front(&mut self, cx: &mut Context<Self>) {
        // A look is not begun while one goes on, and the return is not lost for it: the person may have put an agent in, or mended a path, after this look found the files. It is looked at when the
        // answers are in (`finish_asking`).
        if self.ended {
            return;
        }
        if self.asking {
            self.returned_while_asking = true;
            return;
        }
        // A selected program can lose its session even if its path has stayed the same.
        let chosen = self.wizard() && self.chosen_needs_a_look();
        // The review can be approved immediately. A quick return from sign-in
        // must retire the old result even inside the discovery debounce.
        if !(chosen && self.folders.on_review()) && !worth_another_look(&self.rows, self.asking, self.asked_at.elapsed(), chosen) {
            return;
        }
        self.look_again(cx);
    }

    /// The Mac is looked at again, off the thread that draws, and the programs that the session has no answer of are asked again (`ask`).
    fn look_again(&mut self, cx: &mut Context<Self>) {
        // The look begins now, and from now the card is asking (`ask` says so again when it asks the programs). A Continue that is pressed before the Mac has answered waits for the answer
        // (`press_continue`) and does not set up the agents by the rows of the look before it, which are the ones that did not have the agent that was just put in; and a window that is switched to
        // again while the look goes on does not begin another.
        if let Some(agent) = self.choice.agent() {
            firstrun::forget(agent);
        }
        self.asking = true;
        self.asked_at = Instant::now();
        cx.notify();
        let may_begin = the_look_may_begin();
        self._again = Some(cx.spawn(async move |this, cx| {
            may_begin.await;
            // The lines that stand when the look begins: what Settings said while the card waited its turn is in them.
            let programs = this.update(cx, |this, _| this.programs.clone()).unwrap_or_default();
            let now = cx.background_executor().spawn(async move { quick_look(&programs) }).await;
            let _ = this.update(cx, |this, cx| {
                let selected = this.choice.agent();
                if this.folders.on_review() && let Some(agent) = selected {
                    let before = this.rows.iter().find(|row| row.agent == agent);
                    let after = now.iter().find(|row| row.agent == agent);
                    if before.and_then(|row| row.program.as_ref()) != after.and_then(|row| row.program.as_ref()) {
                        this.review_changed = true;
                        this.review_details = false;
                    }
                }
                plan::review::refresh(&mut this.rows, now, selected);
                this.ask(cx);
            });
        }));
    }

    /// Settings changed the lines of the programs (`[agent_program]`). The card looks at the Mac again with the lines that stand now, at once and whatever the time since the last look: a line is
    /// the person's own word, not a window that came back. The look is the same one the card makes when the window returns, and nothing the lines say is run (`firstrun::rows`). A look that goes on
    /// is not begun twice: it is looked at again when its answers are in (`finish_asking`). The same lines change nothing.
    pub fn programs_said(&mut self, programs: &BTreeMap<String, String>, cx: &mut Context<Self>) {
        if self.programs == *programs {
            return;
        }
        if self.folders.on_review() && let Some(agent) = self.choice.agent() {
            let key = agent.spec().key;
            if self.programs.get(key) != programs.get(key) {
                self.review_changed = true;
                self.review_details = false;
            }
        }
        self.programs = programs.clone();
        if self.asking {
            self.programs_moved_while_asking = true;
        } else {
            self.look_again(cx);
        }
    }

    /// Which scheme the first screen is drawn in: the shell asks it to tell a screen that wears the colours of a scheme sheet that is put away from one that wears another look.
    pub(crate) fn wears(&self) -> &'static str {
        self.theme.scheme
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme != theme {
            self.theme = theme;
            cx.notify();
        }
    }

    pub fn take_keyboard(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        window.focus(&self.focus, cx);
    }

    /// What the welcome says, for tests and scripts: each agent and how it stands, the one line under the marks, the switch and its sentence.
    pub fn describe(&self) -> String {
        if self.wizard() {
            match self.folders.step {
                Step::Folder => return self.describe_folders(),
                Step::Review => return self.describe_review(),
                Step::Agent => {}
            }
        }
        let mut out = String::from("welcome: open\n");
        if self.wizard() {
            out.push_str(&format!("  page: agent\n  footer: [{}] [{}{}]\n", tr!(folders::SKIP), tr!("Continue"), steps::off_mark(self.choice.agent().is_none())));
        } else {
            out.push_str(&format!("  footer: [{}]\n", tr!("Continue")));
        }
        if self.continue_when_heard {
            match self.under() {
                Under::NotHere(agent) => out.push_str(&format!("  continue: waiting for {} to be here\n", agent.title())),
                _ => out.push_str("  continue: waiting for the programs\n"),
            }
        }
        // What the fades at the edges of the body say, as the last frame drew them.
        match self.edges_seen.get() {
            Some((true, true)) => out.push_str("  scroll: more above and below\n"),
            Some((true, false)) => out.push_str("  scroll: more above\n"),
            Some((false, true)) => out.push_str("  scroll: more below\n"),
            _ => {}
        }
        for row in &self.rows {
            let word = if self.asking {
                "looking".to_string()
            } else if self.failed.iter().any(|(agent, _)| *agent == row.agent) {
                "could not be set up".to_string()
            } else {
                // The words of the dots are the page's of Settings, Agents too (`welcome::stand`).
                Dot::of_row(row).stand().plain()
            };
            out.push_str(&format!("  {}: {word}\n", row.agent.title()));
        }
        // The one dim line that names the colours of the dots, each as the dump says its colour (`legend: green Ready or found | grey Not installed`).
        let legend = self.legend();
        if !legend.is_empty() {
            let entries: Vec<String> = legend.iter().map(|entry| format!("{} {}", entry.colour.name(), entry.words)).collect();
            out.push_str(&format!("  legend: {}\n", entries.join(" | ")));
        }
        self.describe_under(&mut out);
        for (agents, why) in self.cannot_run() {
            out.push_str(&format!("  cannot run: {}\n", plan::cannot_run_line(&agents, &why)));
        }
        if !self.done.is_empty() {
            let names: Vec<&str> = self.done.iter().map(|agent| agent.title()).collect();
            out.push_str(&format!("  set up: {}\n", names.join(", ")));
        }
        for (agents, cause) in by_cause(&self.failed) {
            out.push_str(&format!("  failed: {}\n", failure_said(&agents, &cause)));
        }
        if let Some(problem) = &self.trouble {
            out.push_str(&format!("  trouble: {problem}\n"));
        }
        if matches!(self.under(), Under::Everyone) || (matches!(self.under(), Under::Served(_)) && !self.wizard()) {
            let (words, note) = match self.choice.agent() {
                Some(agent) => (plan::switch_words_of(agent), pointer::plain(&plan::switch_note_marked_of(agent))),
                None => (tr!(plan::SWITCH_WORDS).to_string(), plan::switch_note()),
            };
            out.push_str(&format!("  switch: {} ({words})\n", if self.on { "on" } else { "off" }));
            out.push_str(&format!("  note: {note}\n"));
        }
        out
    }

    /// The agents whose program cannot be run, gathered by their reason (`plan::cannot_run`), without one whose set-up failed: that one is red for the set-up, which the lines of `failed` say.
    fn cannot_run(&self) -> Vec<(Vec<Agent>, String)> {
        plan::cannot_run(&self.rows)
            .into_iter()
            .filter_map(|(agents, why)| {
                let agents: Vec<Agent> = agents.into_iter().filter(|agent| !self.failed.iter().any(|(failed, _)| failed == agent)).collect();
                (!agents.is_empty()).then_some((agents, why))
            })
            .collect()
    }

    // ---- what a click does ---------------------------------------------------

    /// The switch was turned. Off, nothing is to be tried: what could not be written is let go, with the marks that said so.
    fn turn(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.on != on {
            self.on = on;
            self.review_details = false;
            if !on {
                self.failed.clear();
                self.partial = None;
                self.tried = false;
            }
            self.refresh_plan();
            self.review_changed = false;
            cx.notify();
        }
    }

    /// A click on Continue (or Enter): each agent that is here and not known to be signed out is given what its card says, when the switch is on. When something could
    /// not be written the screen stays, once, with which agent and why; the next Continue tries those agents again and goes on, whatever
    /// it finds. A setting that could not be saved, which the window said, is not tried a second time: Continue goes on without it, for a
    /// screen that cannot be left is worse than a note that stays off (Settings, Agents turns it on). `clicks` is the place of the click
    /// in its gesture (see `Settling`).
    fn press_continue(&mut self, clicks: usize, cx: &mut Context<Self>) {
        if self.ended {
            return;
        }
        // The first run is three steps, and what its button does is the step's (`steps`): nothing is written until the review's button.
        if self.wizard() {
            match self.folders.step {
                Step::Agent => self.leave_agent_step(cx),
                Step::Folder => self.leave_folder_step(clicks, cx),
                Step::Review => self.apply(clicks, cx),
            }
            return;
        }
        if (!self.failed.is_empty() || self.trouble.is_some()) && !self.settling.takes(Instant::now(), clicks) {
            return;
        }
        // The programs are still being asked, so nothing is known of who is here: the press is not lost (it used to set nothing up, close the card with no word and mark the
        // welcome seen), it waits, with the ring that turns beside Continue, and is done when they have answered (`heard`). The same for a chosen agent that is not here: the press waits, with
        // the same ring, for the window to come back to the front and find it (`back_in_front`), and the choice stays meanwhile.
        if self.asking || self.holds_continue() {
            self.continue_when_heard = true;
            cx.notify();
            return;
        }
        self.continue_now(cx);
    }

    /// Whether Continue has to wait because the agent that is chosen is not here: nothing is written for it, nothing is started, and no other agent takes its place.
    fn holds_continue(&self) -> bool {
        matches!(self.under(), Under::NotHere(_))
    }

    /// What Continue does once the programs have answered: the agents that are here are given what their cards say, as `press_continue` describes.
    fn continue_now(&mut self, cx: &mut Context<Self>) {
        let note_failed = self.trouble.take().is_some();
        // The one plan of this press: what is written and what is fetched are for the agents it names and for no other (`welcome::choice`).
        let plan = self.choice.plan(&self.rows, self.on);
        let places = self.places.clone().unwrap_or_else(Places::current);
        // What the Set up switch of Settings, Agents does for the agent: the skill linked and the hooks put in, each only as far as
        // they are Cursio's.
        let written = choice::write(&plan, &self.done, |agent| agents_page::change(&places, agent, false));
        for agent in written.done {
            self.failed.retain(|(failed, _)| *failed != agent);
            self.done.push(agent);
        }
        for (agent, lines) in written.failed {
            self.failed.retain(|(failed, _)| *failed != agent);
            self.failed.push((agent, cause_of(agent, &lines)));
        }
        // The adapter of each agent that is given a Thread is put on this computer now, while the person reads on, so that the first Thread of
        // it does not wait for the registry (`adapters`, fix105). It is quiet: a Thread that finds it not there installs it as it starts.
        fetch_adapters(&plan);
        if !self.failed.is_empty() && !self.tried {
            self.tried = true;
            self.settling.begin(Instant::now());
            self.bring_why = 2;
            cx.notify();
            return;
        }
        self.finish(note_failed, cx);
    }

    /// Esc: the welcome goes, and sets nothing more up. On the first run's card, which asks, it fetches nothing and starts nothing either, whichever agent is chosen. What Continue had already
    /// set up before a failure kept it open is still said, once. On the page of folders it is the same: the card ends as Continue ended it without the page, and no Thread is started (Skip is
    /// the way to start one without a folder).
    fn close(&mut self, cx: &mut Context<Self>) {
        if self.ended {
            return;
        }
        // A Continue that was waiting for the programs, or for the agent, is not wanted any more.
        self.continue_when_heard = false;
        // On the first run Esc is Skip, on whichever step: nothing is written, fetched or started.
        if self.wizard() {
            self.skip(cx);
            return;
        }
        if self.done.is_empty() && self.failed.is_empty() {
            // Esc sets nothing up, but on the card that has asked nobody (the one that the menu opens again) the first Thread of an agent that is here is as quick as after Continue (b4749): the
            // same fetch, of the same adapters, into Cursio's own folder, for the agents that the choice leaves to Esc (`Choice::escape_plan`: none once the card asks).
            fetch_adapters(&self.choice.escape_plan(&self.rows));
            self.end(WelcomeEvent::Done, cx);
        } else {
            self.finish(self.trouble.is_some(), cx);
        }
    }

    /// The card is over: the window answers the event, once. What follows (a second press of Continue or of Start, a key that repeats) is nobody's, until the window says that it could not
    /// end the card (`fail`).
    fn end(&mut self, event: WelcomeEvent, cx: &mut Context<Self>) {
        self.ended = true;
        cx.emit(event);
    }

    /// The welcome is over: what was set up and what could not be is said once, and the window turns to the first tab. `note_failed` says
    /// that the note at the start of a session could not be turned on and is not asked for again.
    fn finish(&mut self, note_failed: bool, cx: &mut Context<Self>) {
        let (told, note) = self.result(note_failed);
        self.end(WelcomeEvent::Continued { told, note }, cx);
    }

    /// What Continue did, for the window to say: the one quiet line, and whether the note at the start of a session is to be turned on.
    fn result(&self, note_failed: bool) -> (Option<String>, bool) {
        let failed: Vec<Agent> = self.failed.iter().map(|(agent, _)| *agent).collect();
        let told = if self.wizard() { plan::told_after_review(&self.done, &failed) } else { plan::told(&self.done, &failed) };
        let note = !note_failed && plan::plan(&self.rows, true).only(&self.done).note();
        (told, note)
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.folders.on_page() && self.folders_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        match event.keystroke.key.as_str() {
            "escape" => {
                self.close(cx);
                cx.stop_propagation();
            }
            // Enter is Continue's while nothing on the card has the keyboard: a button that has it is pressed by it, and that is all.
            "enter" if self.focus.is_focused(window) => {
                // A key that is held repeats, and a repeat is nobody's second press: `Settling` covers the first moments of a page only.
                if !event.is_held {
                    self.press_continue(1, cx);
                }
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    // ---- the pieces ----------------------------------------------------------

    /// How the dot of an agent's mark is lit: the colour of what Cursio knows of it. Green where it is here (ready, or found with nothing said of its sign-in), amber where
    /// it said it is signed out, quiet where it is not here, red where setting it up failed; none while the programs are still being asked.
    fn light(&self, row: &Row) -> Option<Hsla> {
        if self.asking {
            return None;
        }
        Some(self.ink(plan::Colour::of(Dot::of_row(row), self.failed.iter().any(|(agent, _)| *agent == row.agent))))
    }

    /// The colour a dot is drawn in (the marks' and the legend's: one table, so that the line that names the dots is in the colours of the dots).
    fn ink(&self, colour: plan::Colour) -> Hsla {
        let theme = self.theme;
        match colour {
            plan::Colour::Green => theme.ok,
            plan::Colour::Amber => theme.warn,
            plan::Colour::Grey => theme.text_faint,
            plan::Colour::Red => theme.danger,
        }
    }

    /// What the dots on the marks stand for, each colour once (`plan::legend`): none while the programs are still being asked (no dot is lit yet).
    fn legend(&self) -> Vec<plan::Entry> {
        if self.asking {
            return Vec::new();
        }
        let failed: Vec<Agent> = self.failed.iter().map(|(agent, _)| *agent).collect();
        plan::legend(&self.rows, &failed)
    }

    /// The one dim line that names the dots: a small dot in the colour of each, and its words after it, side by side and breaking to a second line where the card is
    /// too narrow for one. It stands over the switch, outside the body that scrolls. None while there is nothing to name.
    fn legend_line(&self, entries: &[plan::Entry]) -> Option<AnyElement> {
        if entries.is_empty() {
            return None;
        }
        let theme = self.theme;
        let line = div().flex_none().pt(px(self.gap(6.0, 12.0))).flex().flex_wrap().justify_center().gap_x(px(14.0)).gap_y(px(2.0)).text_size(px(NAME)).line_height(px(14.0)).text_color(theme.text_dim);
        Some(
            named(
                line.children(entries.iter().map(|entry| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(widgets::dot(self.ink(entry.colour), 7.0))
                        .child(SharedString::from(entry.words.clone()))
                })),
                || "welcome-legend".to_string(),
            )
            .into_any_element(),
        )
    }

    /// The mark of one agent: its tile with the dot at the tile's corner, its name under it. An agent that is not installed is its tile at half and its name quiet. The dot says
    /// how the agent stands and the mark says it again in words when it is rested on. A press on it chooses the agent for the first Thread (`choosing`), and a press on the one that is
    /// chosen lets it go: the chosen one is lit as a ticked folder of the page that follows is. It is a stop of the Tab key, pressed by Enter and Space as by a click.
    fn cell(&self, ix: usize, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let title = row.agent.title();
        let agent = row.agent;
        let slug = probe::slug(title, String::new);
        let failed = self.failed.iter().any(|(failed, _)| *failed == agent);
        let dot = Dot::of_row(row);
        let away = !self.asking && !failed && dot == Dot::NotInstalled;
        let chosen = self.choice == Choice::Agent(agent);
        let asks = self.first_run();
        let pressable = asks && !self.asking && !self.ended;
        let tile = widgets::brand_tile(MARK, crate::mark::auto_rgb(title), face_of(title), None, theme).when(away, |tile| tile.opacity(NOT_HERE_FADE));
        // The dot stands in a ring of the card's own colour, so that it is read on any logo.
        let ground = design::fill(&theme, Tone::Floating);
        let badge = self.light(row).map(|colour| {
            div()
                .absolute()
                .right(px(-4.0))
                .bottom(px(-4.0))
                .size(px(14.0))
                .flex()
                .items_center()
                .justify_center()
                .shaped(design::Form::Round)
                .bg(ground)
                .child(widgets::dot(colour, 8.0))
        });
        let ink = if away { theme.text_faint } else { theme.text_dim };
        let words = if failed { tr!("could not be set up").to_string() } else { dot.stand().plain() };
        // A found agent says why it has no more than that: Cursio cannot see whether it is signed in (`plan::found_note`). What a program that cannot be run said, and what a set-up that
        // failed said, stand on the screen as lines of their own (`plan::cannot_run`, `failed`), and a tooltip does not say again what is on the screen.
        let hint = (!failed && dot == Dot::Found).then(|| plan::found_note(1));
        let label = format!("{title}: {words}");
        let mark = div()
            .id(SharedString::from(format!("welcome-mark-tip-{title}")))
            .w(px(CELL))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(7.0))
            .when(asks, |mark| {
                mark.shaped(design::Form::Control)
                    .role(gpui_kit::Role::Button)
                    .aria_label(SharedString::from(label.clone()))
                    .aria_selected(chosen)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.press_mark(agent, cx)))
            })
            .when(chosen, move |mark| mark.bg(design::selected(&theme, Tone::Floating)))
            .when(pressable, move |mark| mark.cursor_pointer().map(|mark| controls::fade_fill(mark, design::hover(&theme, Tone::Floating))))
            .child(div().relative().flex_none().size(px(MARK)).child(tile).children(badge))
            // A name too long for the cell breaks at its space (Hermes / Agent) and is never cut short with dots.
            .child(div().max_w_full().text_center().text_size(px(NAME)).line_height(px(14.0)).text_color(ink).child(SharedString::from(title)));
        let mark = match self.mark_stops.get(ix) {
            Some(stop) if asks => controls::key_stop(mark, stop, format!("welcome-mark-{slug}"), &theme),
            _ => mark,
        };
        let mark = match hint {
            Some(hint) => mark.tooltip(widgets::tip_with(label, hint, theme)),
            None => mark.tooltip(widgets::tip_of(label, None, theme)),
        };
        named(mark, move || format!("welcome-mark-{slug}")).into_any_element()
    }

    /// The marks, one for each agent that Cursio knows, in rows of the card: as few rows as `per_row` allows, and as even as they can be (`row_sizes`), so that no row ends with one mark alone.
    fn marks(&self, per_row: usize, cx: &mut Context<Self>) -> Div {
        let mut cells = self.rows.iter().enumerate().map(|(ix, row)| self.cell(ix, row, cx));
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_y(px(self.gap(8.0, 14.0)))
            .children(row_sizes(self.rows.len(), per_row).into_iter().map(|size| div().flex().children(cells.by_ref().take(size))))
    }

    /// A gap of the screen: the first number in a short window (under `SHORT`), the second otherwise.
    fn gap(&self, short: f32, roomy: f32) -> f32 {
        if self.short { short } else { roomy }
    }

    /// The ring that turns, which says that something is being done and that nothing is stuck: before the line that says the agents are being looked for, and beside Continue while it waits
    /// for them. Named `{name}-spin` for a script, and the ring itself `{name}-ring`.
    fn ring(&self, name: &'static str) -> impl IntoElement {
        let theme = self.theme;
        named(
            div().relative().flex_none().size(px(controls::ICON_SMALL)).child(widgets::spinner(controls::ICON_SMALL, theme.text_dim, SharedString::from(format!("{name}-ring")))),
            move || format!("{name}-spin"),
        )
    }

    /// The one line of the status under the marks. In a short window its height is its own (20), not the font's, so that where it falls does not
    /// depend on the machine's fonts.
    fn line(&self, text: impl IntoElement) -> Div {
        div()
            .flex_none()
            .pt(px(self.gap(8.0, 18.0)))
            .text_size(px(13.5))
            .when(self.short, |line| line.line_height(px(20.0)))
            .font_weight(crate::theme::medium())
            .text_color(self.theme.text)
            .child(text)
    }

    /// A line in the tone of the sentence of the page of folders (16 high in a short window, 18 otherwise).
    fn said(&self, text: impl Into<SharedString>) -> Div {
        div().text_size(px(12.5)).line_height(px(self.gap(16.0, 18.0))).text_color(self.theme.text_dim).child(text.into())
    }

    /// A sentence of the card with the words of a page marked in it (`pointer`), laid out as running text that wraps, those words being a press that opens the page. `size` is the size of
    /// the text it stands in, which gives the space between the words. A sentence with no marks is plain words.
    fn sentence(&self, marked: &str, size: f32, cx: &mut Context<Self>) -> Div {
        let mut row = div().flex().flex_wrap().gap_x(px(size * 0.27));
        for piece in pointer::pieces(marked) {
            row = row.child(if piece.press { self.press(piece, cx) } else { div().flex_none().child(SharedString::from(piece.words)).into_any_element() });
        }
        row
    }

    /// The press of a sentence (`sentence`): its words, underlined, with the marks that touch them standing against them, in one piece that is not broken across lines. It is a stop of the
    /// Tab key and is named `welcome-agents-link` for a script.
    fn press(&self, piece: pointer::Piece, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let pressed = div()
            .id("welcome-agents-link")
            .cursor_pointer()
            .underline()
            .hover(move |style| style.text_color(theme.text))
            // A press on the words is theirs and not the row's that they stand in (the row of the switch flips the switch on a click).
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                cx.emit(WelcomeEvent::Agents);
            }))
            .child(SharedString::from(piece.words));
        let pressed = named(controls::key_stop(pressed, &self.agents_focus, "welcome-agents-link", &theme), || "welcome-agents-link".to_string());
        let mut group = div().flex_none().flex();
        if !piece.head.is_empty() {
            group = group.child(SharedString::from(piece.head));
        }
        group = group.child(pressed);
        if !piece.tail.is_empty() {
            group = group.child(SharedString::from(piece.tail));
        }
        group.into_any_element()
    }

    /// The one switch, and the one sentence that is its words. A press on the words flips the switch as a press on the switch does, and the switch takes the keyboard (Space and
    /// Enter flip it). What the switch changes, and where it is undone, stands under its words (`plan::switch_note`).
    fn switch_row(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let on = self.on;
        let id: gpui_kit::ElementId = "welcome-switch".into();
        let flip = Rc::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.turn(!on, cx);
        }));
        // A press on the switch is the library's and is not heard a second time by the row.
        let own = cx.listener(|this, flipped: &bool, _, cx| {
            cx.stop_propagation();
            this.turn(*flipped, cx);
        });
        let ring = window.last_input_was_keyboard() && self.switch_focus.is_focused(window);
        let around = flip.clone();
        // Where the first run is for one agent the switch is for that one, in the singular; the card that the menu opens again is for every agent that is here.
        let (words, note) = match self.choice.agent() {
            Some(agent) => (plan::switch_words_of(agent), plan::switch_note_marked_of(agent)),
            None => (tr!(plan::SWITCH_WORDS).to_string(), plan::switch_note_marked().to_string()),
        };
        let switch = named(
            // The box that the pointer finds the switch in is `HIT` high, which the switch is not: a press on the points above and below
            // it flips it too.
            controls::hit_box(id.clone(), SWITCH)
                .track_focus(&self.switch_focus)
                // The name the Tab key's place has for a script and a test (`controls::stop_here`).
                .key_context(controls::stop_context("welcome-switch"))
                .cursor_pointer()
                .when(ring, move |hit| hit.shadow(controls::focus_ring(&theme)))
                // Enter and Space press the box as a click does, as the key comes up (GPUI does that for a focused element with a click listener), so a press of the key is ONE flip and the repeats of a
                // held key are none. A handler on the key going down as well turned the switch twice, down and up, and left it where it was.
                .on_click(move |event: &ClickEvent, window, cx| around(event, window, cx))
                // The box is the stop (it has the ring, and Space and Enter flip it): the library's switch inside is not a second one, or the
                // first press of Tab would seem to do nothing (the keyboard went from the switch to the same switch).
                .child(Switch::new((id, "switch")).checked(on).tab_stop(false).on_click(own)),
            || "welcome-switch".to_string(),
        );
        named(
            div()
                .id("welcome-switch-row")
                .flex_none()
                .mt(px(self.gap(8.0, controls::LG)))
                .min_h(px(controls::HIT))
                .flex()
                .items_center()
                .gap(px(controls::MD))
                .cursor_pointer()
                .on_click(move |event: &ClickEvent, window, cx| flip(event, window, cx))
                .child(switch)
                // The words may take a second line: in a narrow window, and in Russian, and the switch stays where it is. Under them stands what the switch edits and where it is undone: a line to
                // read before pressing, and no tooltip.
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_size(px(13.5)).line_height(px(19.0)).text_color(theme.text).child(no_widow(&words)))
                        .child(div().text_size(px(12.5)).line_height(px(17.0)).text_color(theme.text_dim).child(self.sentence(&note, 12.5, cx))),
                ),
            || "welcome-switch-words".to_string(),
        )
        .into_any_element()
    }

    /// The container of the body: it scrolls when the screen is longer than the card.
    fn body(&self) -> Stateful<Div> {
        div()
            .id("welcome-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(controls::XL))
            .pb(px(self.gap(6.0, 12.0)))
            .flex()
            .flex_col()
    }
}

impl Focusable for WelcomeView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for WelcomeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        probe::forget();
        let theme = self.theme;
        let viewport = crate::scale::viewport(window);
        self.short = f32::from(viewport.height) < SHORT;
        let short = self.short;
        // The marks fill a low window, so the line that says why Continue was refused stands under the fold with only its top showing through the fade. The first of those lines is taken up
        // into the view (`offset_for_why`) from the second frame that has it (`bring_why`); a window that has room for it does not move.
        if self.bring_why > 0 {
            self.bring_why -= 1;
            if self.bring_why > 0 {
                cx.notify();
            } else if let Some(line) = self.scroll.bounds_for_item(1) {
                let (view, taken) = (self.scroll.bounds(), self.scroll.offset());
                let fade = f32::from(px(FADE).min(view.size.height / 2.0));
                let ends = |bounds: gpui_kit::Bounds<gpui_kit::Pixels>| (f32::from(bounds.top()), f32::from(bounds.bottom()));
                if let Some(up) = offset_for_why(ends(line), ends(view), f32::from(taken.y), fade) {
                    self.scroll.set_offset(gpui_kit::point(taken.x, gpui_kit::px(up)));
                }
            }
        }
        // The card stands a little way down and is 90 % high at the most; in a short window it takes what is left between two small margins.
        let (top, height) = if short {
            (8.0, f32::from(viewport.height) - 16.0)
        } else {
            ((f32::from(viewport.height) * 0.12).clamp(24.0, 120.0), (f32::from(viewport.height) * 0.9).min(720.0))
        };
        let under = self.under();
        let wizard = self.wizard();
        let on_folders = wizard && self.folders.on_page();
        let on_review = wizard && self.folders.on_review();
        // The first run and the row of General that opens it again are for ONE agent, and say so; the card of the palette sets up every agent that is here.
        let title = if wizard { tr!("Set up an agent") } else { tr!("Set up agents") };
        // A step that came takes the keyboard back to the card: the control that had it is not drawn any more.
        if std::mem::take(&mut self.focus_card) {
            window.focus(&self.focus, cx);
        }

        // The body is the marks and what went wrong, and only it scrolls, when the card is lower than it is (a low window, large text, more agents than a row of the card holds, a dozen failures).
        // What Continue gives stands under it and is never scrolled out of the first view: ONE line or ONE switch with its sentence, whichever way things stand. The foot with Continue is under that.
        let mut parts: Vec<AnyElement> =
            vec![div().flex_none().pt(px(if short { 0.0 } else { 4.0 })).child(self.marks(marks_per_row(f32::from(viewport.width)), cx)).into_any_element()];
        // The reasons that Continue was refused stand under the marks, one line for each reason (`by_cause`) and not for each agent. The dots are named once, in one dim line (`legend_line`) that is
        // not one of these parts: it stands with the switch under the body, so that a low window or large text, which scroll the body, never take it under the fold.
        let legend = self.legend_line(&self.legend());
        let reasons = by_cause(&self.failed);
        let last = reasons.len().saturating_sub(1);
        for (at, (agents, cause)) in reasons.into_iter().enumerate() {
            let slug = probe::slug(agents[0].title(), String::new);
            // What a person does next is said once, at the end of the last reason: the next Continue tries those agents again and goes on, whatever it finds (`press_continue`).
            let said = if at == last { format!("{} {}", failure_said(&agents, &cause), tr!("Continue tries again, then goes on.")) } else { failure_said(&agents, &cause) };
            parts.push(
                named(
                    div()
                        .flex_none()
                        .pt(px(8.0))
                        .text_size(px(12.5))
                        .line_height(px(18.0))
                        .text_color(theme.danger)
                        .child(no_widow(&said)),
                    move || format!("welcome-failed-{slug}"),
                )
                .into_any_element(),
            );
        }
        // A program that is here and cannot be run says that, and why, on the screen, whatever else it holds, and it is no tooltip: what happened on one line and the reason that asking the program
        // gave, in the program's own words, on the next. These come after the lines of a set-up that failed, which `bring_why` takes up into the view as the first of the parts after the marks.
        for (agents, why) in self.cannot_run() {
            let slug = probe::slug(agents[0].title(), String::new);
            parts.push(
                named(
                    div()
                        .flex_none()
                        .pt(px(8.0))
                        .flex()
                        .flex_col()
                        .text_size(px(12.5))
                        .line_height(px(18.0))
                        .text_color(theme.danger)
                        .child(no_widow(&plan::cannot_run_what(&agents)))
                        .child(no_widow(&crate::thread_states::capitalised(crate::firstrun::broken_cause(&why)))),
                    move || format!("welcome-cannot-run-{slug}"),
                )
                .into_any_element(),
            );
        }
        if let Some(problem) = self.trouble.clone() {
            parts.push(
                div().flex_none().pt(px(8.0)).text_size(px(12.5)).text_color(theme.danger).child(SharedString::from(problem)).into_any_element(),
            );
        }
        // What stands under the marks and stays where it is while the body scrolls: ONE line, or the switch with its sentence, whichever way things stand (`Under`).
        let mut under_parts: Vec<AnyElement> = Vec::new();
        match &under {
            Under::Looking => {
                // The ring that turns says that it is being done and that nothing is stuck; the words are as they were.
                let looking = div().flex().items_center().gap(px(controls::SM)).child(self.ring("welcome-looking")).child(tr!(LOOKING));
                under_parts.push(self.line(looking).text_color(theme.text_dim).into_any_element());
            }
            Under::NoneFound => under_parts.push(self.line(self.sentence(&plan::none_found_marked(), 13.5, cx)).into_any_element()),
            Under::SignIn(agents) => under_parts.push(self.line(self.sentence(&plan::sign_in_marked_of(agents), 13.5, cx)).into_any_element()),
            Under::NeedsSignIn(agent) => {
                under_parts.push(self.line(self.sentence(&plan::sign_in_marked_of(&[*agent]), 13.5, cx)).into_any_element());
                under_parts.push(self.said(Self::next_said()).pt(px(2.0)).into_any_element());
            }
            Under::Pick => {
                under_parts.push(self.line(no_widow(Self::pick_line())).into_any_element());
                under_parts.push(self.said(Self::pick_said()).pt(px(2.0)).into_any_element());
            }
            Under::NotHere(agent) => {
                under_parts.push(self.line(self.sentence(&Self::not_here_marked(*agent), 13.5, cx)).into_any_element());
                under_parts.push(self.said(Self::not_here_said()).pt(px(2.0)).into_any_element());
            }
            Under::Everyone => under_parts.push(self.switch_row(window, cx)),
            // The first step says how the agent stands and what comes next; what would be changed for it is the review's (`steps`). A card that is not the three steps keeps the switch for the agent it was given.
            Under::Served(agent) if wizard => {
                under_parts.push(self.line(no_widow(&self.ready_line(*agent))).into_any_element());
                under_parts.push(self.said(Self::next_said()).pt(px(2.0)).into_any_element());
            }
            Under::Served(_) => under_parts.push(self.switch_row(window, cx)),
            Under::Broken(_) | Under::Nothing => {}
        }
        // The room after the last thing of the screen is the settle's while it has something, the body's otherwise (and the page of folders' own). What stands in it is the line that names the dots
        // and, under it, the switch or the one line that says where to go next: both stay where they are while the body scrolls.
        let settle: Vec<AnyElement> = if on_review {
            // The review's one switch, the only thing it lets the person leave out, stands under its body.
            self.review_switch(window, cx).into_iter().collect()
        } else {
            legend.into_iter().chain(under_parts).collect()
        };
        // The centered Continue button already has room above it. Give the extra gap back to
        // the scroll view when a refusal has to fit between both fades in a short card.
        let extra_gap = !short || on_review || self.failed.is_empty();
        let settle = (!on_folders && !settle.is_empty())
            .then(|| div().id("welcome-settle").flex_none().flex().flex_col().px(px(controls::XL))
                .when(extra_gap, |row| row.pb(px(self.gap(6.0, 12.0))))
                .children(settle));
        let body = if on_folders {
            self.body().children(self.folders_parts(window, cx))
        } else if on_review {
            self.body().children(self.review_parts(cx))
        } else if settle.is_some() {
            self.body().pb(px(0.0)).children(parts)
        } else {
            self.body().children(parts)
        };

        // More above or below what the body shows is said by a fade at that edge, painted when the body is.
        let fades = edge_fades(self.scroll.clone(), design::fill(&theme, Tone::Floating), self.edges_seen.clone());

        // Tab walks the stops of the welcome, round from the last to the first, and never the ones of the window behind it (a stop
        // there is covered: nothing shows where it is, and Return would press it).
        div()
            .id("welcome")
            .focus_trap("welcome-trap", &self.focus)
            .key_context("Welcome")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(top))
            .bg(theme.scrim)
            .on_key_down(cx.listener(Self::key_down))
            // The click that is not on the card does nothing: the first thing
            // a person sees is not to be lost by a stray click.
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            // The top strip moves or zooms the window while the welcome is open.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(28.0))
                    .on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        crate::workspace::drag_window(event, window, cx);
                    }),
            )
            // The card arrives as every sheet does: it fades in and rises a few points in a moment, and is there at once where motion is not wanted.
            .child(controls::arrive(
                widgets::card_of(theme, crate::design::CARD)
                    .w(px(WIDTH))
                    .max_w(gpui_kit::relative(0.94))
                    .max_h(px(height))
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        cx.stop_propagation();
                    }))
                    .child(
                        div()
                            .flex_none()
                            .px(px(controls::XL))
                            .pt(px(if short { 10.0 } else { 22.0 }))
                            .pb(px(if short { 2.0 } else { 14.0 }))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_x(px(12.0))
                            .text_size(px(21.0))
                            // In a short window the title's line is 26 high, not the 34 of the font's own: the head is what the first view has to give back.
                            .when(short, |title| title.line_height(px(26.0)))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(named(div().child(title), || "welcome-title".to_string()))
                            .when(wizard, |head| head.child(self.step_strip())),
                    )
                    .child(widgets::scrolling(body, &self.scroll).child(fades))
                    .children(settle)
                    .child(if wizard {
                        self.wizard_foot(short, cx)
                    } else {
                        div()
                            .min_h(px(if short { 44.0 } else { 56.0 }))
                            .flex_none()
                            .px(px(controls::XL))
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(10.0))
                            // Continue was pressed while the programs were still being asked: the same ring as the line under the marks says it is being done, and no second button is made for it.
                            .when(self.continue_when_heard, |foot| foot.child(self.ring("welcome-continue")))
                            .child(named(
                                widgets::button("welcome-next", tr!("Continue"), Kind::Primary, theme)
                                    .track_focus(&self.next_focus)
                                    .key_context(controls::stop_context("welcome-next"))
                                    .on_click(cx.listener(|this, event: &ClickEvent, _, cx| this.press_continue(event.click_count(), cx))),
                                || "welcome-next".to_string(),
                            ))
                    }),
                "welcome-arrive",
            ))
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_share_their_rows_evenly_and_never_leave_one_alone_unless_it_is_the_only_one() {
        assert_eq!(row_sizes(13, 6), [5, 4, 4]);
        assert_eq!(row_sizes(13, 7), [7, 6]);
        assert_eq!(row_sizes(13, 4), [4, 3, 3, 3]);
        assert_eq!(row_sizes(13, 13), [13]);
        assert_eq!(row_sizes(7, 6), [4, 3]);
        assert_eq!(row_sizes(0, 6), Vec::<usize>::new());
        assert_eq!(row_sizes(1, 6), [1]);
        for per_row in 1..=14 {
            for count in 0..=40 {
                let rows = row_sizes(count, per_row);
                assert_eq!(rows.iter().sum::<usize>(), count, "{count} in rows of {per_row}: {rows:?}");
                assert_eq!(rows.len(), count.div_ceil(per_row), "no more rows than they need: {count} in {per_row}: {rows:?}");
                assert!(rows.iter().all(|&size| size <= per_row), "{count} in {per_row}: {rows:?}");
                assert!(rows.windows(2).all(|pair| pair[0] >= pair[1] && pair[0] - pair[1] <= 1), "even, longer first: {count} in {per_row}: {rows:?}");
                // Rows of two cannot take an odd count without one mark alone; wider rows always can.
                if per_row >= 3 && rows.len() > 1 {
                    assert!(rows.iter().all(|&size| size >= 2), "a mark alone on a row: {count} in {per_row}: {rows:?}");
                }
            }
        }
    }

    #[test]
    fn the_line_of_why_is_taken_up_until_its_end_is_clear_of_the_fade_and_never_further_than_its_start_allows() {
        // (line top and foot, body top and foot, taken up now, fade) -> how far it is taken up
        type Row = ((f32, f32), (f32, f32), f32, f32, Option<f32>);
        let table: [Row; 7] = [
            // Whole and clear already: it stays where it is, however far the body was taken.
            ((200.0, 244.0), (100.0, 330.0), 0.0, 40.0, None),
            ((330.0, 374.0), (100.0, 330.0), -300.0, 40.0, None),
            // Under the fold: up until its end is clear of the fade at the foot.
            ((330.0, 374.0), (100.0, 330.0), 0.0, 40.0, Some(-84.0)),
            // Where the fade at the foot is all that is in the way.
            ((280.0, 324.0), (100.0, 330.0), 0.0, 40.0, Some(-34.0)),
            // A view too low for both fades: the start stays clear of the one at the top and the end goes into the other.
            ((120.0, 182.0), (0.0, 120.0), 0.0, 40.0, Some(-80.0)),
            // A line taller than the view clears: the same, from where the body stands.
            ((300.0, 480.0), (100.0, 330.0), -50.0, 40.0, Some(-160.0)),
            // Right at the fade's edge: not moved for the sake of half a point.
            ((246.0, 290.0), (100.0, 330.0), 0.0, 40.0, None),
        ];
        for (line, view, taken, fade, want) in table {
            let got = offset_for_why(line, view, taken, fade);
            match (got, want) {
                (Some(got), Some(want)) => assert!((got - want).abs() < 0.01, "{line:?} in {view:?} taken {taken}: {got}, wanted {want}"),
                _ => assert_eq!(got, want, "{line:?} in {view:?} taken {taken}"),
            }
        }
    }

    #[test]
    fn a_row_holds_as_many_marks_as_the_card_has_room_for_and_one_at_the_least() {
        for viewport in [120.0_f32, 300.0, 420.0, 560.0, 700.0, 1000.0, 4000.0] {
            let per_row = marks_per_row(viewport);
            let inside = WIDTH.min(0.94 * viewport) - 2.0 * controls::XL;
            assert!(per_row >= 1);
            assert!(per_row == 1 || per_row as f32 * CELL <= inside, "{per_row} marks of {CELL} do not go into {inside} at {viewport}");
            assert!((per_row + 1) as f32 * CELL > inside - 2.0, "one more mark would still have gone into {inside} at {viewport} with {per_row}");
        }
    }

    #[test]
    fn a_body_says_there_is_more_above_and_below_from_where_it_stands_and_how_far_it_can_go() {
        // (how far it was taken up, how far it can go) -> (more above, more below)
        let table: [(f32, f32, (bool, bool)); 7] = [
            (0.0, 0.0, (false, false)),
            // Nothing to scroll: it fits.
            (0.0, 0.4, (false, false)),
            (0.0, 300.0, (false, true)),
            (-120.0, 300.0, (true, true)),
            (-300.0, 300.0, (true, false)),
            // A scroll that has not quite got to an end is at it.
            (-0.5, 300.0, (false, true)),
            (-299.5, 300.0, (true, false)),
        ];
        for (offset, most, edges) in table {
            assert_eq!(edges_of(offset, most), edges, "{offset} of {most}");
        }
    }

    /// The fade is the card's colour at the edge and nothing where it ends, and never takes any of the colour back on the way in.
    #[test]
    fn the_fade_goes_from_the_whole_colour_to_none_and_never_comes_back() {
        assert_eq!((fade_left(0.0), fade_left(1.0)), (1.0, 0.0));
        let steps: Vec<f32> = (0..=64).map(|ix| fade_left(ix as f32 / 64.0)).collect();
        assert!(steps.windows(2).all(|pair| pair[1] <= pair[0]), "{steps:?}");
        // Outside the fade it is the colour before it and none after it.
        assert_eq!((fade_left(-1.0), fade_left(2.0)), (1.0, 0.0));
        // The bands are a whole number of points high where the fade has its whole height, so that none leaves a seam against the next.
        assert_eq!(FADE % FADE_BANDS as f32, 0.0);
    }

    #[test]
    fn a_failure_takes_no_continue_for_a_moment_and_never_the_second_click_of_a_double_click() {
        let at = Instant::now();
        let mut settling = Settling::default();
        // Nothing has been put in front of the person yet: a single click is theirs.
        assert!(settling.takes(at, 1));
        settling.begin(at);
        assert!(!settling.takes(at, 1), "a click as it is shown is a part of the gesture that showed it");
        assert!(!settling.takes(at + Duration::from_millis(500), 1));
        assert!(settling.takes(at + Settling::FOR, 1), "after the pause a click is an answer");
        // The second click of a double click is not an answer, however late it is read.
        assert!(!settling.takes(at + Duration::from_secs(5), 2));
        assert!(!Settling::default().takes(at, 2));
    }

    #[test]
    fn the_line_that_says_the_programs_are_asked_is_kept_to_its_least_and_no_longer() {
        let (least, ms) = (Duration::from_millis(400), Duration::from_millis);
        assert_eq!(kept_for(ms(0), least), ms(400));
        assert_eq!(kept_for(ms(150), least), ms(250));
        assert_eq!(kept_for(ms(399), least), ms(1));
        // Programs that took the time already are not made to wait for more, however long they took.
        assert_eq!(kept_for(ms(400), least), Duration::ZERO);
        assert_eq!(kept_for(Duration::from_secs(9), least), Duration::ZERO);
        // A run that holds nothing takes the answer at once.
        assert_eq!(kept_for(ms(0), Duration::ZERO), Duration::ZERO);
        assert_eq!(LOOKING_LEAST, ms(400));
    }

    #[test]
    fn the_end_of_a_long_path_is_what_is_shown_of_it() {
        assert_eq!(tail("~/.claude/settings.json", 30), "~/.claude/settings.json");
        assert_eq!(tail("/Users/someone/very/long/path/to/an/agents/settings.json", 20), "\u{2026}gents/settings.json");
    }

    #[test]
    fn what_went_wrong_is_one_sentence_with_the_agent_named_once_and_no_number_of_the_system() {
        let lines = vec!["Codex: cannot write /x/.codex/config.toml: Permission denied (os error 13)".to_string()];
        assert_eq!(
            why_not(Agent::Codex, &lines),
            "Codex could not be set up: cannot write /x/.codex/config.toml: Permission denied."
        );
        // A line that does not name the agent is taken as it is, and with none at all there is still a sentence.
        assert_eq!(
            why_not(Agent::Claude, &["cannot link the skill: File exists".to_string()]),
            "Claude Code could not be set up: cannot link the skill: File exists."
        );
        assert_eq!(why_not(Agent::Pi, &[]), "pi could not be set up: its settings could not be written.");
        // The command line's own name for itself is not said to a person in a window, before the agent's name or after it.
        for line in [
            "cursio: cannot link ~/.claude/skills/cursio: Permission denied (os error 13)",
            "Claude Code: cursio: cannot link ~/.claude/skills/cursio: Permission denied (os error 13)",
        ] {
            assert_eq!(
                why_not(Agent::Claude, &[line.to_string()]),
                "Claude Code could not be set up: cannot link ~/.claude/skills/cursio: Permission denied."
            );
        }
    }

    /// A reason that several agents share is ONE entry (a refused Continue with a home that cannot be written to was one red sentence for each of thirteen agents), in the order the reasons
    /// came, and a reason that one agent alone has stays that agent's own sentence, as it was.
    #[test]
    fn the_agents_that_failed_for_one_reason_are_one_line_and_each_other_reason_is_its_own() {
        let denied = "cannot write the settings: Permission denied".to_string();
        let exists = "cannot link the skill: File exists".to_string();
        let failed = vec![(Agent::Claude, denied.clone()), (Agent::Pi, exists.clone()), (Agent::Codex, denied.clone()), (Agent::Cursor, denied.clone())];
        assert_eq!(by_cause(&failed), vec![(vec![Agent::Claude, Agent::Codex, Agent::Cursor], denied), (vec![Agent::Pi], exists)]);
        assert!(by_cause(&[]).is_empty());
        // The agents of one reason are named in one sentence, three by their names and more by their number (`plan::names`), so that the line stays one line.
        let three = failure_said(&[Agent::Claude, Agent::Codex, Agent::Cursor], "x");
        assert!([Agent::Claude, Agent::Codex, Agent::Cursor].iter().all(|agent| three.contains(agent.title())), "{three}");
        let four = failure_said(&[Agent::Claude, Agent::Codex, Agent::Cursor, Agent::Pi], "x");
        assert!(four.contains('4') && !four.contains(Agent::Claude.title()), "{four}");
        // An agent alone is the sentence it always was.
        assert_eq!(failure_said(&[Agent::Pi], "x"), why_not(Agent::Pi, &["x".to_string()]));
    }
}
