//! The welcome: shown once, when Cursio is first opened, and again from the palette ("Set Up Agents"). It is one screen of setup and
//! asks nothing about which agent to start or which tab to open: a mark for each agent that Cursio knows, with a dot that says whether
//! it is ready, has to sign in or is not installed; one sentence of what Cursio does for the ones that are ready; one switch for that,
//! on; and Continue. Continue gives each agent that is ready what its card says (`welcome::plan`), with the code that the Set up
//! switch of Settings, Agents runs, and goes away to the first tab, which is what a new tab is (`Workspace::open_first_tab`): an empty
//! Thread with the agent that is ready, in which no word is sent until the person writes, or a plain shell where `new_tab = "terminal"`
//! says so. Esc and the word Skip go to that tab as well, and set nothing up.
//!
//! "What exactly?" shows in a small table what is put in each agent, and in which file. When something cannot be written the screen
//! stays, says which agent and why, and Continue tries again once before it goes on. What the programs of the agents say of
//! themselves is asked in the background: the window never waits for one, and says nothing of how an agent stands until they have all
//! answered.
//!
//! Cursio never installs anything. With no agent found, "Show how to install" shows the line that installs each one, and with some found
//! and some not, one quiet line under the rows names the ones that are not here and has "Install…", which shows the lines of those; each line has
//! the control that the Agents page has for it: a press types the line into a new shell tab and leaves its Return to the person
//! (`WelcomeEvent::Install`, which the window answers as it answers that control, with `Workspace::open_tab_typing`, and then waits for the
//! program of that tab to end, as for a sign-in, to bring the card back: `shell::sign_in_back`). Nothing here runs a line, and a line that is typed is
//! the person's to run.

use crate::assets;
use crate::controls;
use crate::design::{self, Surface as _, Tone};
use crate::firstrun::{self, Found, Row};
use crate::probe::{self, named};
use crate::scale::px;
use crate::settings_ui::agents_page::{self, Places};
use crate::theme::Theme;
use crate::welcome::plan::{self, Dot};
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
use std::rc::Rc;
use std::time::{Duration, Instant};

// These tests run in GPUI's test context, which the kit has only with its test support: the offscreen shape.
#[cfg(all(test, feature = "offscreen"))]
mod window_tests;

// The second page of the first run: the folders that the agents have worked in.
mod folders_page;
use folders_page::Folders;

// The title and the sentences of the first card are wrapped as `text-wrap: balance` wraps them.
mod balance;

// The short list of the keys that came along from another terminal.
mod moved_keys;
use crate::keymap::keys_apply::Moved;
use crate::design::Shaped;

// Three keys worth knowing, quiet, at the end of a calm card (b5212).
mod finish_keys;
use crate::welcome::finish_keys::Key as FinishKey;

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
    /// An agent's own sign-in is to be started in a terminal tab. The welcome goes away for it, as it covers the window, and the window
    /// brings it back when the program of that tab ends (`shell::sign_in_back`), with `Left` put back in it.
    SignIn(Agent),
    /// The line that installs this agent is to be typed into a new shell tab, and not run: its Return is the person's. The card goes away for
    /// it, as it covers the window, and the window brings it back when the program of that tab ends (`shell::sign_in_back`, as for a sign-in), with
    /// `Left` put back in it and the agent looked for again; a tab that the person closes first brings nothing back. The agent is named for that.
    Install(Agent, String),
    /// Continue was pressed and the folder that the page after it ticked, or one that it was asked for, is where the person starts: it is opened
    /// as a tab as Open Folder does (`Workspace::start_in_folder`), and the first tab goes if nothing was done in it. `told` and `note` are what
    /// `Continued` says.
    Started { folder: std::path::PathBuf, told: Option<String>, note: bool },
    /// The card came back from an install that did not finish (`WelcomeView::tried_install`) and its door was pressed: the card goes away as Skip sends it, and the tab that the install ran in is
    /// shown, where it is still open, with what the install said in it (b5344).
    ShowInstallTab(crate::layout::PaneId),
    /// The line that says what macOS may ask for later was pressed: the Settings window opens on the page `macOS permissions`, and the card stays where it is.
    OpenPermissions,
}

impl EventEmitter<WelcomeEvent> for WelcomeView {}

/// What the card holds that is the person's and not the machine's, kept while a sign-in is gone through in a tab and put back when the
/// card comes back: the switch, and the agents whose sign-in was gone through. The card that comes back is a new one, asked again, and a switch that was turned off must not be on
/// again behind the person's back (Continue writes into the agents' folders for the ones that are ready).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    on: bool,
    went: Vec<Agent>,
}

const WIDTH: f32 = 560.0;

/// The door of an install that did not finish: the tab that it ran in, with what it said (b5344).
pub(crate) const SHOW_THE_TERMINAL: &str = tr_const!("Show the terminal");

/// How wide the card is in a window `window_width` points wide: `WIDTH`, and no wider than 94 % of the window.
fn card_width(window_width: f32) -> f32 {
    WIDTH.min(0.94 * window_width)
}

/// The room that the box of the switch keeps at each side of what it holds: less in a short window.
fn box_pad(short: bool) -> f32 {
    if short { 10.0 } else { controls::MD }
}

/// How wide the room for a paragraph of the body itself is: the card less what the body keeps at each side. The ring round the card is painted as a shadow and takes no room of its
/// own (`widgets::card_of`), so the room is the whole of the width; a window test measures it. The title and the sentences are wrapped as `text-wrap: balance` wraps them
/// (`balance`), which needs the room that they are given, before they are laid out: a room that is too small by a point would make a line that fits break.
fn body_room(window_width: f32) -> f32 {
    card_width(window_width) - 2.0 * controls::XL
}

/// How wide the room for a sentence is in the box of the switch: the room of the body without what the box keeps at each side.
fn box_room(window_width: f32, short: bool) -> f32 {
    body_room(window_width) - 2.0 * box_pad(short)
}

/// The gap between the title and the word Skip that closes the card.
const TITLE_GAP: f32 = 12.0;

/// How wide a button of `widgets::button` is, worked out for a room: its word at 14 with 14 of room at each side. A point is left off each side, so that the room that is left beside it is never less
/// than what the layout gives (a room that is too small makes a line that fits break, and one that is a little too big only loses a little of the balance). In Russian the words are longer.
fn button_room(window: &Window, word: &str) -> f32 {
    balance::line_width(window, word, 14.0, gpui_kit::FontWeight::MEDIUM) + 2.0 * 13.0
}

/// How wide the room for the title is on the first page: the card without what its head keeps at each side, the word Skip, and the gap before it.
fn title_room(window: &Window) -> f32 {
    (body_room(design_width(window)) - button_room(window, tr!("Skip")) - TITLE_GAP).max(0.0)
}

/// The gap between the line that stands in the foot and Continue.
const FOOT_GAP: f32 = 10.0;

/// How wide the room for the line in the foot is: the foot, which is as wide as the body, less the gap and Continue, which is its word at 14 with 14 of room at each side (`widgets::button`).
/// A point is left off each side of the button, so that the room is never less than what the layout gives (a room that is too small makes a line that fits break, and one that is a little
/// too big only loses a little of the balance). In Russian the word is longer, and so the line has less.
fn foot_room(window: &Window) -> f32 {
    body_room(design_width(window)) - FOOT_GAP - button_room(window, tr!("Continue"))
}

/// How many lines the update line takes where it stands in the foot, counted where the layout draws it: no wider than the width it is set to (`update_line`) and no wider than the room that is
/// really left beside Continue, which is `FOOT_SLACK` less than `foot_room`. Counted at `foot_room` itself a sentence that sits on the edge of three lines and four (Russian, in the window's
/// card) was three there and four on the screen, and its foot was given no air.
fn foot_line_count(window: &Window) -> usize {
    let room = foot_room(window);
    if room < 40.0 {
        return 1;
    }
    let weight = gpui_kit::FontWeight::NORMAL;
    let set = balance::width(window, tr!(plan::UPDATE_LINE), 12.5, weight, room);
    balance::lines(window, tr!(plan::UPDATE_LINE), 12.5, weight, set.min(room - FOOT_SLACK))
}

/// How wide the window is in design points, the units that the card is laid out in (`scale`), so that what is worked out of it, the room of a sentence, is the room that the layout has.
fn design_width(window: &Window) -> f32 {
    f32::from(crate::scale::viewport(window).width)
}

/// A window lower than this is short: the card is given less air (a smaller head and foot, less between its parts and from the edge of the
/// window, and lines of a set height), so that in 560 x 360 the marks, the line, one or two lines that ask to sign in, the switch with its
/// sentence, "What exactly?" and Continue are all in the first view, and a body that goes on does so only for what is added to it (a third
/// line to sign in, the extra lines of the mix). The cards of Claude Code and Codex are the only ones that can say that an agent has to sign
/// in, so two is the most today. The roomy card, 90 % of the window, holds the marks, the line, two sign-in lines, the switch with the
/// sentence under it and "What exactly?" with nothing scrolled from 500 (at 440, where it was, it held one of them with 10 points short, and
/// two from 489); the update line (`plan::UPDATE_LINE`, two lines of the sentence's size) is under that sentence in the roomy card and costs
/// it about 40 points more, which it holds from about 505, so SHORT is 540: a window lower than that has the line in the foot, beside
/// Continue, where it takes nothing from the body that the first view has to hold (build33_update_notices, u5).
const SHORT: f32 = 540.0;

/// A window lower than this has no line about what macOS may ask for later (`permissions_words`): the body of the roomy card is drawn to the point for what it holds (the update line in the box of the switch, two
/// rows that carry a step and `What exactly?` under them go to the foot of a card of 486 to 519, `LOW_CARD`), and one more line at its end would put a fade on a body that had none. The first window of the
/// app is 760 high, and the page that the line is about is in Settings in any window.
const PERMISSIONS_FROM: f32 = 640.0;

/// The leading of the update line where it stands in the foot beside Continue. The sentence names where each kind of agent is asked (about
/// 125 characters), so in the narrowest foot it may take three lines, and three lines of 14.5 are 43.5 points, inside the 44 that a short
/// window's foot has anyway: the foot and the body over it keep their height (the pins of `fix14_welcome_small`) whatever the font sets in
/// two lines or three. Two lines of it (29 points) stay level with Continue, as they did.
const FOOT_LEADING: f32 = 14.5;

/// The leading of the same line in the foot of a roomy card, which is 56 high and not 44: three lines of 16 are 48, inside it, and the line is not packed as it is in a short foot (the sentences of the box have 18 for this size).
const FOOT_LEADING_ROOMY: f32 = 16.0;

/// From this many lines of the update line in the foot the foot is given `FOOT_AIR` above and below it: three lines fit its least height, and a fourth (Russian, where the word on `Continue` is long and
/// the room beside it narrow) made the foot the line's own height, with its last line on the card's edge.
const FOOT_AIR_FROM: usize = 4;
const FOOT_AIR: f32 = 10.0;

/// The two points that `foot_room` leaves off the button beside the line, one at each side: the room it gives is a little too big on purpose, and what the layout really gives the line is that much less.
const FOOT_SLACK: f32 = 2.0;

/// How many rows that carry a step (an agent that says it is signed out, or that is only found) make a list too long for the box of the switch to keep the update line. The roomy card was drawn
/// for two of them (see `SHORT`) and each one takes 26 points more: in a window 900 high (the card is 720 at the most) the box with the line at its foot and `What exactly?` under it are in the first
/// view up to ten of them, with eleven `What exactly?` stood half under the fade and with thirteen 33 points under it (b4943). From this many the line stands in the foot beside Continue, as it does in
/// a short window and where no agent is ready: it is about the app and not about an agent, it takes about 40 points from the body, and what the body is for (the switch, `What exactly?`) stays in the first view.
const LONG_LIST: usize = 11;

/// A roomy card lower than this (a window from 540 to 577 high: the card is 90 % of it) holds two rows that carry a step with the update line in its box and `What exactly?` under it, and no third:
/// with a third row the box ended 9 points under the foot of the body (19 under what the fade leaves clear), as the third row of a 700 x 540 window (b4946). From the third row on the line is in the foot.
const LOW_CARD: f32 = 520.0;

/// What the text model of the card (`describe`) puts after a row that offers a `Sign in`, for the scripts that read it: said once, so that the row of the list and the line of a found agent never say it two ways.
const SIGN_IN_MARK: &str = " [Sign in]";

/// How big the mark of an agent is.
const MARK: f32 = 36.0;

/// The least a mark is drawn when the row of them is made to fit, and how far apart they stand then (the usual gap is `controls::SM + 2`).
const MARK_LEAST: f32 = 24.0;
const MARK_GAP: f32 = 6.0;

/// The size of the marks and the gap between them, for `count` agents in a card `card` points wide: `MARK` and the usual gap while they all stand
/// in one row (nine agents did, and so do eleven), and where they would not, the least gap and the size that puts them all in the row, down to
/// `MARK_LEAST`. A second row of marks is 46 points taken from the first view, which in the least window is the switch, "What exactly?" and
/// Continue with one or two lines to sign in (`fix14_welcome_small`): thirteen agents went on to a second row of three marks, and the
/// switch, "What exactly?" and Continue went under the fold.
fn marks_fit(count: usize, card: f32) -> (f32, f32) {
    // The card has `controls::XL` of padding at each side of the body, and a point of border.
    let room = card - 2.0 * controls::XL - 2.0;
    let count = count.max(1) as f32;
    let usual = controls::SM + 2.0;
    if count * MARK + (count - 1.0) * usual <= room {
        return (MARK, usual);
    }
    (((room - (count - 1.0) * MARK_GAP) / count).floor().clamp(MARK_LEAST, MARK), MARK_GAP)
}

/// The mark of one agent, `size` points square, as the first screen draws it and as the rows of Settings, Agents do: its logo on a tile of
/// its own colour, and one dot at the corner that says how it stands (green when it is ready, amber for one step, a sign-in or an update, red when
/// its Check failed; none when it is only found, for a dot is what Cursio knows and nothing says of a found agent whether it is signed in). An agent that is not installed is its own tile faded on the ground it
/// stands on (half of it, as the reference fades what is not available: a palette row, a field of a group and an icon that are disabled are half, half and four tenths), with a grey dot that is not faded. It was a
/// fill darker than the ground (`Tone::Sunken`, #080808 on #191919), so seven rows of the list of Settings, Agents read as holes beside the ones that are here. `None` is no dot yet: the programs are still being asked.
pub(crate) fn agent_tile(theme: Theme, title: &str, size: f32, stand: Option<Stand>) -> Div {
    let logo = crate::mark::auto_logo(title);
    let face = match logo {
        Some(path) => widgets::Face::Logo(path),
        None => widgets::Face::Initials(crate::rail::monogram(title)),
    };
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
        Some(Stand::Found | Stand::NotInstalled) | None => None,
    };
    widgets::brand_tile(size, crate::mark::auto_rgb(title), face, ring, theme)
}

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

/// How much longer the line is kept when the programs have answered `asked_for` after the card asked, if it stays `least` at the least: nothing once that has passed.
fn kept_for(asked_for: Duration, least: Duration) -> Duration {
    least.saturating_sub(asked_for)
}

/// The least that line stays for this run: `LOOKING_LEAST`, and nothing where nothing is shown to a person's eye (a scripted run takes its pictures of how things end, and a picture
/// that is kept still has no line to hold). A test that wants the line kept says so on its card (`looking_least`); the cards of the others are told at once, as they were.
fn looking_least() -> Duration {
    if cfg!(test) || !widgets::fades() { Duration::ZERO } else { LOOKING_LEAST }
}

/// What "What exactly?" says under its table.
const TABLE_NOTE: &str = tr_const!(
    "Watching tells Cursio when an agent waits. Skill and note teach the agent what Cursio can do. \
    A settings file that is changed is kept as it was, beside it."
);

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

/// The command that installs an agent, in its box. It is shown whole (it wraps in a narrow card, as on the Agents page, and is not cut:
/// it is read before it is typed), and never run from here.
fn command_box(theme: &Theme, line: &'static str) -> Div {
    div()
        .min_w_0()
        .px(px(controls::SM))
        .py(px(5.0))
        .shaped(crate::design::Form::Chip)
        .tone(theme, Tone::Sunken)
        .text_size(px(11.5))
        .line_height(px(16.0))
        .text_color(theme.text)
        .child(SharedString::from(line))
}

/// The end of a long path, the part that says where it is: `…/projects/cursio`.
pub(crate) fn tail(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    format!("\u{2026}{}", crate::graphemes::tail(text, most.saturating_sub(1)))
}

/// What went wrong with one agent, as a sentence a person can use: the first of the lines that the writing gave, with the agent's name
/// not said twice, the name of the program that said it left off (the line is the command line's) and the number of the system's error
/// left off (the words before it say the same).
fn why_not(agent: Agent, lines: &[String]) -> String {
    let title = agent.title();
    let first = lines.first().map(String::as_str).unwrap_or(tr!("its settings could not be written"));
    let first = first.strip_prefix("cursio: ").unwrap_or(first);
    let cause = first.strip_prefix(&format!("{title}: ")).unwrap_or(first);
    let cause = cause.strip_prefix("cursio: ").unwrap_or(cause);
    let cause = cause.find(" (os error").map_or(cause, |at| &cause[..at]);
    tr_f!("{title} could not be set up: {cause}.", title = title, cause = cause.trim().trim_end_matches('.'))
}

/// What the welcome shows of this Mac, looked at once when it opens: the agents and how each stands, and where their folders are (none:
/// this Mac as it is; a test gives a folder of its own, so that nothing of a real agent is touched).
struct Facts {
    rows: Vec<Row>,
    places: Option<Places>,
    /// Whether `node` was found where programs are looked for (`firstrun::node_is_here`): on a PC that has none, the Thread of Claude Code, Codex and pi cannot start, and where
    /// one of them is offered the screen says so (`plan::node_line`).
    node_found: bool,
}

impl Facts {
    fn here() -> Facts {
        Facts { rows: firstrun::rows(), places: None, node_found: firstrun::node_is_here() }
    }
}

pub struct WelcomeView {
    focus: FocusHandle,
    /// The switch, as a stop of the Tab key: Space and Enter flip it while it has the keyboard.
    switch_focus: FocusHandle,
    /// The line that says what macOS may ask for later, as a stop of the Tab key: Enter and Space press it as a click does.
    permissions_focus: FocusHandle,
    theme: Theme,
    /// The agents, as they stand: where each is and what it said of itself.
    rows: Vec<Row>,
    /// The one switch: whether Continue sets up the agents that are ready.
    on: bool,
    /// Whether "What exactly?" shows its table.
    exactly: bool,
    /// Whether the lines that install an agent are shown (no agent was found).
    installing: bool,
    /// The agent whose install the person ran from a card before this one, and the tab it ran in where that is still open (`tried_install`): the card says that the install did not finish when the
    /// look at the programs finds no program of that agent (`install_failed`), and has the door to the tab.
    install_tried: Option<(Agent, Option<crate::layout::PaneId>)>,
    /// The agents that Continue has set up.
    done: Vec<Agent>,
    /// The agents that it could not set up, and why, in a sentence each.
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
    /// The agents whose own sign-in the person has gone through from this card, or from one that this card came back from (`Left`). Cursio still cannot see whether such an agent is signed in, if it
    /// is one that is only found, and the step that offered the sign-in is not offered again: the same quiet `Sign in` under the same words would say that the first did nothing, for as long as the
    /// card stood (b4942). The first message of its Thread says it where the agent is not.
    went: Vec<Agent>,
    /// When the programs were asked last (`ask`).
    asked_at: Instant,
    /// How long the line that says so stays at the least, from then (`looking_least`).
    looking_least: Duration,
    /// The wait that keeps the line after the programs have answered, until it is time to take it away.
    _holding: Option<Task<()>>,
    /// Where the agents' folders are, for what Continue writes (none: this Mac as it is).
    places: Option<Places>,
    /// Whether `node` was found, when the card opened (`Facts`).
    node_found: bool,
    scroll: ScrollHandle,
    /// Which child of the body "What exactly?" was in the last frame: where the body is taken when the table opens.
    exactly_at: usize,
    /// Whether the body had more above and below what it showed, when it was last drawn: what the fades at its edges say (none yet).
    edges_seen: Rc<Cell<Option<(bool, bool)>>>,
    /// Whether the window of the last frame was short (see `SHORT`).
    short: bool,
    /// What the line about the asks of macOS said in the last frame, none where it was not drawn (`permissions_line`): the text model has it.
    permissions_said: Option<String>,
    /// The second page, of folders: what the history of the agents named, and which page is shown (`folders_page`).
    folders: Folders,
    /// The keys of the person's other terminals that are Cursio's now, up to five (`moved_keys`): none until the look is over, and none for a person who moved none.
    moved: Vec<Moved>,
    _moving: Option<Task<()>>,
    /// The keys that the line at the end of the body named in the last frame, none where it was not drawn (`finish_keys`): the text model has them.
    finish_keys_said: Vec<FinishKey>,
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

/// What each agent is now (`firstrun::rows`); a test that said what its cards show (`stand_in_agents`) is given that again, so that it can change what an agent is between two looks, and
/// a test that said nothing is given nothing: it never looks at this Mac (a card of a window test that was given its own rows showed the rows of whatever Mac ran it once it asked again).
fn rows_now() -> Vec<Row> {
    #[cfg(all(test, feature = "offscreen"))]
    {
        STAND_INS.with(|stand_ins| stand_ins.borrow().clone()).unwrap_or_default()
    }
    #[cfg(not(all(test, feature = "offscreen")))]
    {
        firstrun::rows()
    }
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
/// the test of `shell::sign_in_back` when six of them ran at once; b336). The look is over at once and is told from the thread that asked.
fn look(rows: &[Row], tell: impl Fn(Found) + Send + Sync + 'static) {
    if stood_in() {
        tell(Found::Done);
        return;
    }
    firstrun::probe_in_background(rows, tell);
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

impl WelcomeView {
    pub fn new(theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        #[cfg(all(test, feature = "offscreen"))]
        if let Some(rows) = STAND_INS.with(|stand_ins| stand_ins.borrow().clone()) {
            return Self::with(theme, Facts { rows, places: None, node_found: true }, window, cx);
        }
        let mut view = Self::with(theme, Facts::here(), window, cx);
        view.ask(cx);
        view.look_for_moved_keys(cx);
        view
    }

    /// The welcome over the facts it is given: nothing of this Mac is looked at, and no program is asked (a test gives its own).
    fn with(theme: Theme, facts: Facts, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let view = WelcomeView {
            focus: cx.focus_handle(),
            switch_focus: cx.focus_handle().tab_stop(true),
            permissions_focus: cx.focus_handle().tab_stop(true),
            theme,
            rows: facts.rows,
            on: true,
            exactly: false,
            installing: false,
            install_tried: None,
            done: Vec::new(),
            failed: Vec::new(),
            tried: false,
            settling: Settling::default(),
            trouble: None,
            asking: false,
            _asking: None,
            continue_when_heard: false,
            went: Vec::new(),
            asked_at: Instant::now(),
            looking_least: looking_least(),
            _holding: None,
            places: facts.places,
            node_found: facts.node_found,
            scroll: ScrollHandle::new(),
            exactly_at: 0,
            edges_seen: Rc::new(Cell::new(None)),
            short: false,
            permissions_said: None,
            folders: Folders::new(),
            moved: Vec::new(),
            _moving: None,
            finish_keys_said: Vec::new(),
        };
        window.focus(&view.focus, cx);
        view
    }

    /// Something said that a setting could not be saved (the file could not be written, or was not as it should be). The screen stays, and
    /// the next Continue goes on without that setting once the line has been read (see `Settling`).
    pub fn fail(&mut self, problem: String, cx: &mut Context<Self>) {
        self.trouble = Some(problem);
        self.settling.begin(Instant::now());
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
                if let Some(row) = self.rows.iter_mut().find(|row| row.agent == agent) {
                    row.probe = probe;
                }
            }
            Found::ByShell(agent) => {
                if let Some(row) = self.rows.iter_mut().find(|row| row.agent == agent) {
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

    /// The programs have answered and the line that says they are being asked is gone: a Continue that was pressed meanwhile is answered now, with what they said (`press_continue`).
    fn finish_asking(&mut self, cx: &mut Context<Self>) {
        self.asking = false;
        if std::mem::take(&mut self.continue_when_heard) {
            self.continue_now(cx);
        }
        cx.notify();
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

    /// What is kept of the card while the person is away from it for a sign-in.
    pub fn leaving(&self) -> Left {
        Left { on: self.on, went: self.went.clone() }
    }

    /// The card is back from a sign-in, new and asking the agents again: what the person had set is as they left it.
    pub fn back_from(&mut self, left: Left, cx: &mut Context<Self>) {
        self.went = left.went;
        self.turn(left.on, cx);
    }

    /// A sign-in that was gone through in a tab is over: what was known of the agent is asked again, so that its dot turns to what it is
    /// now (signed in, or still signed out), and the card says nothing of how the agents stand until they have answered, as when it opens.
    /// The rest of the card is as it was, and the keyboard is where it was.
    pub fn ask_again(&mut self, agent: Agent, cx: &mut Context<Self>) {
        firstrun::forget(agent);
        // Where each program is, as well: an agent that was not here when the card opened and has been installed since (the install that the card
        // sent to a tab) is found where programs are looked for, which the rows keep from when the card opened. Only the rows of agents that were
        // not here are taken again: the others are what the card was given or found, and are asked below.
        let now = rows_now();
        for row in self.rows.iter_mut().filter(|row| !row.here) {
            if let Some(found) = now.iter().find(|found| found.agent == row.agent && found.here) {
                *row = found.clone();
            }
        }
        self.ask(cx);
        cx.notify();
    }

    /// Of these agents, those for which setting up did not fail: the line that says who is ready (and the row that says who is only found) names these and no others, so
    /// that no red line stands under a word that says an agent is ready.
    fn not_failed(&self, agents: &[Agent]) -> Vec<Agent> {
        agents.iter().copied().filter(|agent| !self.failed.iter().any(|(failed, _)| failed == agent)).collect()
    }

    /// What the welcome says, for tests and scripts: each agent and how it stands, the line under the marks, the switch, and what
    /// "What exactly?" shows when it is open.
    pub fn describe(&self) -> String {
        if self.folders.on_page() {
            return self.describe_folders();
        }
        let mut out = String::from("welcome: open\n");
        out.push_str(&format!("  footer: [{}]\n", tr!("Continue")));
        if self.continue_when_heard {
            out.push_str("  continue: waiting for the programs\n");
        }
        if let Some(said) = &self.permissions_said {
            out.push_str(&format!("  permissions: {said}\n"));
        }
        out.push_str(&self.describe_finish_keys());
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
            let sign_in = if !self.asking && self.offers_sign_in(row.agent, Dot::of_row(row)) { SIGN_IN_MARK } else { "" };
            out.push_str(&format!("  {}: {word}{sign_in}\n", row.agent.title()));
        }
        let readiness = plan::readiness(&self.rows);
        if self.asking {
            out.push_str(&format!("  line: {}\n", tr!(LOOKING)));
            out.push_str("  still asking the programs\n");
        } else if readiness.none_found() {
            // After an install that did not finish the line says so and has the door to its tab before `Show how to install` (b5344).
            match self.install_failed() {
                Some((agent, tab)) => {
                    let door = if tab.is_some() { format!(" [{SHOW_THE_TERMINAL}]") } else { String::new() };
                    out.push_str(&format!("  line: {}{door} [{}]\n", plan::install_did_not_finish(agent), firstrun::SHOW_HOW_TO_INSTALL));
                }
                None => out.push_str(&format!("  line: {} [{}]\n", plan::none_found(), firstrun::SHOW_HOW_TO_INSTALL)),
            }
            if self.installing {
                self.describe_install_lines(&mut out, None);
            }
        } else if let Some(line) = plan::ready_line(&self.not_failed(&readiness.ready)) {
            out.push_str(&format!("  line: {line}\n"));
        }
        if !readiness.none_found()
            && let Some((agent, tab)) = self.install_failed()
        {
            let door = if tab.is_some() { format!(" [{SHOW_THE_TERMINAL}]") } else { String::new() };
            out.push_str(&format!("  line: {}{door}\n", plan::install_did_not_finish(agent)));
        }
        if !self.asking {
            for agent in &readiness.needs_sign_in {
                out.push_str(&format!("  line: {} [Sign in]\n", plan::sign_in_line(*agent)));
            }
            // An agent that is here and that nothing says anything of has a row of its own, with its quiet step, and one sentence says why it is not ready.
            let found = self.not_failed(&readiness.found);
            for agent in &found {
                let step = if self.offers_sign_in(*agent, Dot::Found) { SIGN_IN_MARK } else { "" };
                out.push_str(&format!("  line: {}{step}\n", plan::found_line(*agent)));
            }
            if !found.is_empty() && !self.short {
                out.push_str(&format!("  note: {}\n", plan::found_note(found.len())));
            }
        }
        // Where a Thread is offered on a PC and `node` was not found: the line that says the Thread needs it.
        if !self.asking
            && let Some(line) = plan::node_line(&readiness, cfg!(windows), self.node_found)
        {
            out.push_str(&format!("  line: {line}\n"));
        }
        if !self.done.is_empty() {
            let names: Vec<&str> = self.done.iter().map(|agent| agent.title()).collect();
            out.push_str(&format!("  set up: {}\n", names.join(", ")));
        }
        for (_, why) in &self.failed {
            out.push_str(&format!("  failed: {why}\n"));
        }
        if let Some(problem) = &self.trouble {
            out.push_str(&format!("  trouble: {problem}\n"));
        }
        if !self.asking && readiness.serves() {
            out.push_str(&format!("  switch: {} ({})\n", if self.on { "on" } else { "off" }, tr!(plan::SWITCH_WORDS)));
            out.push_str(&format!("  sentence: {}\n", tr!(plan::ONE_SENTENCE)));
            let all = plan::plan(&self.rows, true);
            if let Some(line) = all.not_taught_line() {
                out.push_str(&format!("  also: {line}\n"));
            }
            out.push_str(&format!("  exactly: {} [{}]\n", if self.exactly { "open" } else { "closed" }, tr!("What exactly?")));
            if self.exactly {
                for gets in all.gets() {
                    let watching = if gets.watching == plan::Watching::Writes { "yes" } else { "itself" };
                    let yes = |on: bool| if on { "yes" } else { "no" };
                    let place = if gets.place.is_empty() { String::new() } else { format!(" ({})", gets.place) };
                    let why = gets.why_not_taught().map(|why| format!("; {}", tr!(why))).unwrap_or_default();
                    out.push_str(&format!(
                        "    {}: watching {watching}, skill {}, note {}{place}{why}\n",
                        gets.agent.title(),
                        yes(gets.skill),
                        yes(gets.note)
                    ));
                }
            }
        }
        // Some agents are here and some are not: the line that names the ones that are not, with its action and, once it is pressed, their lines (the last of the body, as it is drawn).
        if !self.asking && readiness.some_are_not_here() {
            out.push_str(&format!("  not here: {} [Install…]\n", plan::not_here_line(&readiness.not_here).unwrap_or_default()));
            if self.installing {
                self.describe_install_lines(&mut out, Some(readiness.not_here.as_slice()));
            }
        }
        out.push_str(&self.describe_moved());
        // The look for a newer Cursio is said whatever else the screen says (it is under the sentence of the switch, or in the foot).
        out.push_str(&format!("  update line: {}\n", tr!(plan::UPDATE_LINE)));
        out
    }

    /// The lines that install an agent, as `describe` says them: where the card comes back from, then each line with its control and the sentence beside it where the card has one.
    fn describe_install_lines(&self, out: &mut String, only: Option<&[Agent]>) {
        out.push_str(&format!("    install back: {}\n", Self::palette_words()));
        for (agent, how) in firstrun::get_its().into_iter().filter(|(agent, _)| only.is_none_or(|only| only.contains(agent))) {
            match how {
                firstrun::GetIt::Line(line) => out.push_str(&format!("    install: {}: {line} [{}]\n", agent.title(), firstrun::INSTALL_IN_A_TERMINAL)),
                // Where the card has no line for this system and says where to look: the words, and no control to type them.
                firstrun::GetIt::Words(words) => out.push_str(&format!("    install: {}: {words}\n", agent.title())),
            }
            if let Some(note) = firstrun::install_note(agent) {
                out.push_str(&format!("    install note: {}: {}\n", agent.title(), tr!(note)));
            }
        }
    }

    // ---- what a click does ---------------------------------------------------

    /// The switch was turned. Off, nothing is to be tried: what could not be written is let go, with the marks that said so.
    fn turn(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.on != on {
            self.on = on;
            if !on {
                self.failed.clear();
                self.tried = false;
            }
            cx.notify();
        }
    }

    /// A click on "What exactly?": the table is shown, or put away. When it opens the body is taken to where it is, so that a low window
    /// shows it and not only a button over a table that is below the edge.
    fn toggle_exactly(&mut self, cx: &mut Context<Self>) {
        self.exactly = !self.exactly;
        if self.exactly {
            self.scroll.scroll_to_item(self.exactly_at);
        }
        cx.notify();
    }

    /// A click on Show how to install, when no agent was found: the lines that install each agent are shown, or put away again. Nothing is
    /// run and nothing is copied.
    fn toggle_install_lines(&mut self, cx: &mut Context<Self>) {
        self.installing = !self.installing;
        cx.notify();
    }

    /// A press on the control of an install line: the window is asked to type the line into a new shell tab, and to bring the card back when
    /// the program that the person runs there ends. It is not run, and nothing is written or copied by the card.
    fn type_in_new_tab(&mut self, agent: Agent, line: &'static str, cx: &mut Context<Self>) {
        cx.emit(WelcomeEvent::Install(agent, line.to_string()));
    }

    /// The card is back from the install of `agent` that it sent to a tab (`shell::sign_in_back`), and `tab` is that tab where it is still open (b5344). Whether the install did finish is not said here: it
    /// is what the look at the programs finds (`install_failed`), which the window has asked for as it brought the card back.
    pub fn tried_install(&mut self, agent: Agent, tab: Option<crate::layout::PaneId>, cx: &mut Context<Self>) {
        self.install_tried = Some((agent, tab));
        cx.notify();
    }

    /// The install that this card (or the one it came back from) sent to a tab, when it is over and the agent is still not here: the look at the programs has answered, and found no program of it.
    /// None while the programs are being asked (the card says nothing of how the agents stand until they have answered), and for an install that worked.
    fn install_failed(&self) -> Option<(Agent, Option<crate::layout::PaneId>)> {
        let (agent, tab) = self.install_tried?;
        (!self.asking && self.rows.iter().any(|row| row.agent == agent && !row.here)).then_some((agent, tab))
    }

    /// A press on the door of an install that did not finish: the card goes away and the tab that the install ran in is shown, with its own words.
    fn show_install_tab(&mut self, tab: crate::layout::PaneId, cx: &mut Context<Self>) {
        cx.emit(WelcomeEvent::ShowInstallTab(tab));
    }

    /// The door of an install that did not finish: the tab where it ran, in the row of the card's other buttons (`Show how to install` beside it where no agent was found).
    fn install_tab_door(&self, tab: crate::layout::PaneId, cx: &mut Context<Self>) -> AnyElement {
        named(
            widgets::button("welcome-install-tab", tr!(SHOW_THE_TERMINAL), Kind::Secondary, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.show_install_tab(tab, cx))),
            || "welcome-install-tab".to_string(),
        )
        .into_any_element()
    }

    /// A click on Sign in: the agent's own sign-in goes to a terminal tab, and what was known of it is forgotten, so that the next look at
    /// the agents asks again.
    fn sign_in(&mut self, agent: Agent, cx: &mut Context<Self>) {
        firstrun::forget(agent);
        self.went_through(agent);
        cx.emit(WelcomeEvent::SignIn(agent));
    }

    /// The person has gone through the sign-in of `agent` (or is going): see `went`.
    fn went_through(&mut self, agent: Agent) {
        if !self.went.contains(&agent) {
            self.went.push(agent);
        }
    }

    /// Whether the row of an agent that is here and not ready carries the step that signs in. One that said it is signed out always does (that is a fact, and the step is the way to mend it); one that
    /// is only found does until the person has gone through its sign-in (b4942).
    fn offers_sign_in(&self, agent: Agent, dot: Dot) -> bool {
        match dot {
            Dot::NeedsSignIn => true,
            Dot::Found => !self.went.contains(&agent),
            Dot::Ready | Dot::NotInstalled => false,
        }
    }

    /// A click on Continue (or Enter): each agent that is ready is given what its card says, when the switch is on. When something could
    /// not be written the screen stays, once, with which agent and why; the next Continue tries those agents again and goes on, whatever
    /// it finds. A setting that could not be saved, which the window said, is not tried a second time: Continue goes on without it, for a
    /// screen that cannot be left is worse than a note that stays off (Settings, Agents turns it on). `clicks` is the place of the click
    /// in its gesture (see `Settling`).
    fn press_continue(&mut self, clicks: usize, cx: &mut Context<Self>) {
        if (!self.failed.is_empty() || self.trouble.is_some()) && !self.settling.takes(Instant::now(), clicks) {
            return;
        }
        // The programs are still being asked, so nothing is known of who is ready: the press is not lost (it used to set nothing up, close the card with no word and mark the
        // welcome seen), it waits, with the ring that turns beside Continue, and is done when they have answered (`heard`).
        if self.asking {
            self.continue_when_heard = true;
            cx.notify();
            return;
        }
        self.continue_now(cx);
    }

    /// What Continue does once the programs have answered: the agents that are ready are given what their cards say, as `press_continue` describes.
    fn continue_now(&mut self, cx: &mut Context<Self>) {
        let note_failed = self.trouble.take().is_some();
        let plan = plan::plan(&self.rows, self.on);
        let places = self.places.clone().unwrap_or_else(Places::current);
        for agent in plan.agents() {
            if self.done.contains(&agent) {
                continue;
            }
            // What the Set up switch of Settings, Agents does for the agent: the skill linked and the hooks put in, each only as far as
            // they are Cursio's.
            let lines = agents_page::change(&places, agent, false);
            self.failed.retain(|(failed, _)| *failed != agent);
            if lines.is_empty() {
                self.done.push(agent);
            } else {
                self.failed.push((agent, why_not(agent, &lines)));
            }
        }
        // The adapter of each agent that is given a Thread is put on this computer now, while the person reads on, so that the first Thread of
        // it does not wait for the registry (`adapters`, fix105). It is quiet: a Thread that finds it not there installs it as it starts.
        self.fetch_adapters(self.on);
        if !self.failed.is_empty() && !self.tried {
            self.tried = true;
            self.settling.begin(Instant::now());
            cx.notify();
            return;
        }
        self.after_continue(note_failed, cx);
    }

    /// The cards' keys of the agents whose adapter is put on this computer in the background: the agents that the plan gives a Thread to
    /// (`Plan::adapters`), with the switch as `on` says.
    fn adapters_to_fetch(&self, on: bool) -> Vec<&'static str> {
        plan::plan(&self.rows, on).adapters()
    }

    /// Puts those adapters on this computer in the background (`adapters::install_in_background`: nothing is told or waited for, and a test
    /// and a scripted window never reach for the network). What Continue does, and what Skip does (b4749).
    fn fetch_adapters(&self, on: bool) {
        for name in self.adapters_to_fetch(on) {
            #[cfg(test)]
            FETCHED.with(|fetched| fetched.borrow_mut().push(name));
            crate::adapters::install_in_background(name);
        }
    }

    /// Esc and Skip: the welcome goes, and sets nothing more up. What Continue had already set up before a failure kept it open is
    /// still said, once.
    fn close(&mut self, cx: &mut Context<Self>) {
        // A Continue that was waiting for the programs is not wanted any more.
        self.continue_when_heard = false;
        // On the page of folders Esc is the page's Skip.
        if self.folders.on_page() {
            self.skip(cx);
            return;
        }
        if self.done.is_empty() && self.failed.is_empty() {
            // Skip sets nothing up, but the first Thread of an agent that is here is as quick as after Continue (b4749): the same fetch, of the same
            // adapters, into Cursio's own folder, with the switch taken as on, for the switch is about what is written into the agents' folders and this is not.
            self.fetch_adapters(true);
            cx.emit(WelcomeEvent::Done);
        } else {
            self.finish(self.trouble.is_some(), cx);
        }
    }

    /// The welcome is over: what was set up and what could not be is said once, and the window turns to the first tab. `note_failed` says
    /// that the note at the start of a session could not be turned on and is not asked for again.
    fn finish(&mut self, note_failed: bool, cx: &mut Context<Self>) {
        let (told, note) = self.result(note_failed);
        cx.emit(WelcomeEvent::Continued { told, note });
    }

    /// What Continue did, for the window to say: the one quiet line, and whether the note at the start of a session is to be turned on.
    fn result(&self, note_failed: bool) -> (Option<String>, bool) {
        let failed: Vec<Agent> = self.failed.iter().map(|(agent, _)| *agent).collect();
        let told = plan::told(&self.done, &failed);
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

    /// The mark of one agent, `size` points square: its logo on a tile of its own colour, and one dot at the corner that says how it stands. An
    /// agent that is not installed is its own tile at half and a grey dot (`agent_tile`). While the programs are asked there is no dot yet. A
    /// failure shows as a red dot. A mark with no dot because the agent is only found says why when it is pointed at: Cursio cannot see whether it is signed in.
    fn mark(&self, row: &Row, size: f32) -> AnyElement {
        let title = row.agent.title();
        let slug = probe::slug(title, String::new);
        let failed = self.failed.iter().any(|(agent, _)| *agent == row.agent);
        let stand = if failed { Some(Stand::Failed) } else { (!self.asking).then(|| Dot::of_row(row).stand()) };
        let theme = self.theme;
        let tile = named(agent_tile(theme, title, size, stand), move || format!("welcome-mark-{slug}"));
        if stand != Some(Stand::Found) {
            return tile.into_any_element();
        }
        let label = format!("{title}: {}", Stand::Found.plain());
        div()
            .id(SharedString::from(format!("welcome-mark-tip-{}", row.agent.title())))
            .flex_none()
            .child(tile)
            .tooltip(widgets::tip_with(label, plan::found_note(1), theme))
            .into_any_element()
    }

    /// The row of marks, one for each agent that Cursio knows, `size` points each and `gap` apart (`marks_fit` says both).
    fn marks(&self, size: f32, gap: f32) -> Div {
        div().flex_none().flex().flex_wrap().items_center().gap(px(gap)).children(self.rows.iter().map(|row| self.mark(row, size)))
    }

    /// A gap of the screen: the first number in a short window (under `SHORT`), where one or two lines that ask to sign in have to leave the
    /// switch, "What exactly?" and Continue in the first view, the second otherwise. A control keeps at least `controls::HIT` in both.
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

    /// A line of the status under the marks. In a short window its height is its own (20), not the font's, so that where it falls does not
    /// depend on the machine's fonts.
    fn line(&self, text: impl IntoElement) -> Div {
        div()
            .flex_none()
            .pt(px(self.gap(6.0, 14.0)))
            .text_size(px(13.5))
            .when(self.short, |line| line.line_height(px(20.0)))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .text_color(self.theme.text)
            .child(text)
    }

    /// The rows of the agents that are here and not ready, ONE list of two columns: the sentence of each, and its one next step, the small action that starts its own sign-in in a terminal tab. Every agent
    /// that is not ready carries its step on its own row, and the steps stand in ONE column, at the end of the widest sentence, whatever the sentence is: they stood where each sentence ended, and twelve
    /// `Sign in` were a ragged edge (b4947). One that said it is signed out has its sentence in the tone of the screen and the step as a button; one that is only found has both quiet (dim words, a step
    /// with nothing round it), for nothing says that it needs the step. A sentence and its step are cells of one height, so that they stand level whatever the font sets the line at: the height of
    /// the step (28, and `HIT` for a quiet step and in a short window, where the row has the height of the action). `below_marks` says that the first row is the line under the marks (nothing is ready).
    fn agent_rows(&self, rows: &[(Agent, Stand)], below_marks: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mut words = div().flex_none().flex().flex_col();
        let mut steps = div().flex_none().flex().flex_col().items_start();
        for (ix, (agent, stand)) in rows.iter().copied().enumerate() {
            let found = stand == Stand::Found;
            let (said, tone, weight, kind) = if found {
                (plan::found_line(agent), theme.text_dim, gpui_kit::FontWeight::NORMAL, Kind::Quiet)
            } else {
                (plan::sign_in_line(agent), theme.text, gpui_kit::FontWeight::MEDIUM, Kind::Secondary)
            };
            let height = if found || self.short { controls::HIT } else { 28.0 };
            // The air above the row: the first of them is the line under the marks when nothing is ready.
            let above = if below_marks && ix == 0 {
                self.gap(10.0, 14.0)
            } else if found {
                self.gap(0.0, 2.0)
            } else {
                self.gap(2.0, 6.0)
            };
            let cell = || div().flex_none().pt(px(above)).h(px(height + above)).flex().items_center();
            words = words.child(
                cell()
                    .whitespace_nowrap()
                    .text_size(px(13.5))
                    .when(self.short, |text| text.line_height(px(20.0)))
                    .font_weight(weight)
                    .text_color(tone)
                    .child(SharedString::from(said)),
            );
            // An agent whose sign-in was gone through and that Cursio still cannot see keeps its words and has no step: the cell is empty, and the column stays a column.
            if !self.offers_sign_in(agent, if found { Dot::Found } else { Dot::NeedsSignIn }) {
                steps = steps.child(cell());
                continue;
            }
            let slug = probe::slug(agent.title(), String::new);
            let mut action = widgets::button(("sign-in", ix), stand.action().unwrap_or_default(), kind, theme);
            if found {
                // A step that nothing says is needed is as short as the action of a short window (24, not 28) and has the colour of its own words, so that the rows of twelve agents that are
                // only found are a list that is quiet and short enough to leave the switch on the screen, and not a wall of white `Sign in`.
                action = action.h(px(controls::HIT)).text_color(theme.text_dim);
            } else if self.short {
                action = action.h(px(controls::HIT));
            }
            steps = steps.child(cell().child(named(
                action.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.sign_in(agent, cx))),
                move || format!("sign-in-{slug}"),
            )));
        }
        div().flex_none().flex().gap(px(controls::MD)).child(words).child(steps)
    }

    /// A line in the tone of the sentence under the switch (16 high in a short window, 18 otherwise).
    fn said(&self, text: impl Into<SharedString>) -> Div {
        div().text_size(px(12.5)).line_height(px(self.gap(16.0, 18.0))).text_color(self.theme.text_dim).child(text.into())
    }

    /// A line in the tone of `said` that is wrapped as `text-wrap: balance` wraps it (`balance`): where it takes more than one line they are about as long as each other, and the
    /// last is not one short word under a full line. `room` is the width that it is given where it stands.
    fn said_balanced(&self, text: &str, room: f32, window: &Window) -> Div {
        self.said(SharedString::from(text.to_string())).max_w(px(balance::width(window, text, 12.5, gpui_kit::FontWeight::NORMAL, room)))
    }

    /// The one switch, with its words, and the one sentence under it (true of every agent), and a line for what the sentence does not say of
    /// an agent that is here: that it is watched and not taught, or that it tells Cursio by itself. A press on the words flips the switch as a
    /// press on the switch does, and the switch takes the keyboard (Space and Enter flip it).
    fn switch_box(&self, window: &Window, update_in_box: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let on = self.on;
        let id: gpui_kit::ElementId = "welcome-switch".into();
        let flip = Rc::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.turn(!on, cx);
        }));
        // A press on the switch is the library's and is not heard a second time by its box or by the row.
        let own = cx.listener(|this, flipped: &bool, _, cx| {
            cx.stop_propagation();
            this.turn(*flipped, cx);
        });
        let ring = window.last_input_was_keyboard() && self.switch_focus.is_focused(window);
        let around = flip.clone();
        let switch = named(
            // The box that the pointer finds the switch in is `HIT` high, which the switch is not: a press on the points above and below
            // it flips it too.
            controls::hit_box(id.clone(), SWITCH)
                .track_focus(&self.switch_focus)
                .cursor_pointer()
                .when(ring, move |hit| hit.shadow(controls::focus_ring(&theme)))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        // A held key repeats, and a repeat is nobody's second press: the first turns the switch over, the rest are heard and left.
                        if !event.is_held {
                            this.turn(!on, cx);
                        }
                        cx.stop_propagation();
                    }
                }))
                .on_click(move |event: &ClickEvent, window, cx| around(event, window, cx))
                // The box is the stop (it has the ring, and Space and Enter flip it): the library's switch inside is not a second one, or the
                // first press of Tab would seem to do nothing (the keyboard went from the switch to the same switch).
                .child(Switch::new((id, "switch")).checked(on).tab_stop(false).on_click(own)),
            || "welcome-switch".to_string(),
        );
        let all = plan::plan(&self.rows, true);
        let room = box_room(design_width(window), self.short);
        let sentence = tr!(plan::ONE_SENTENCE);
        div()
            .flex_none()
            .mt(px(self.gap(6.0, controls::LG)))
            .p(px(box_pad(self.short)))
            .shaped(crate::design::Form::Card)
            .tone(&theme, Tone::Sunken)
            .flex()
            .flex_col()
            .gap(px(self.gap(4.0, 6.0)))
            .child(named(
                div()
                    .id("welcome-switch-row")
                    .min_h(px(controls::HIT))
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .cursor_pointer()
                    .on_click(move |event: &ClickEvent, window, cx| flip(event, window, cx))
                    // The words may be narrower than they are long: in a narrow window, and in Russian, they take a second line and the switch stays in its box (it was pushed out of it).
                    .child(div().flex_1().min_w_0().text_size(px(13.5)).text_color(theme.text).child(tr!(plan::SWITCH_WORDS)))
                    .child(switch),
                || "welcome-switch-words".to_string(),
            ))
            .child(named(self.said_balanced(sentence, room, window), || "welcome-sentence".to_string()))
            // Who is not taught yet is ONE line (the reasons are in the table of "What exactly?").
            .children(all.not_taught_line().map(|line| self.said_balanced(&line, room, window)))
            // The look for a newer Cursio, said last and in the same tone: it is about the app and not about an agent. A short window has it
            // in the foot instead (`update_line`, `render`), for the body there is full to the point, and so has a long list of agents (`LONG_LIST`).
            .when(update_in_box, |column| column.child(self.update_line(false, window)))
    }

    /// The one dim line that says Cursio asks GitHub, npm and the agents' download pages once a day which versions are newest and where that is
    /// turned off (`plan::UPDATE_LINE`): the last line of the box of the switch, or beside Continue (`in_foot`) where the window is short or
    /// no agent is ready to have a box. Beside Continue it is set on `FOOT_LEADING`, so that three lines of it, which a narrow foot may need,
    /// stay inside the foot's own height and move neither the foot nor the body over it.
    fn update_line(&self, in_foot: bool, window: &Window) -> impl IntoElement {
        let words = if in_foot {
            // Balanced as the same line in the box is, for the room that is left beside Continue: in Russian in the least window it took four lines and the last was one word.
            let room = foot_room(window);
            div()
                .text_size(px(12.5))
                .line_height(px(if self.short { FOOT_LEADING } else { FOOT_LEADING_ROOMY }))
                .text_color(self.theme.text_dim)
                .when(room >= 40.0, |line| line.max_w(px(balance::width(window, tr!(plan::UPDATE_LINE), 12.5, gpui_kit::FontWeight::NORMAL, room))))
                .child(tr!(plan::UPDATE_LINE))
        } else {
            self.said_balanced(tr!(plan::UPDATE_LINE), box_room(design_width(window), self.short), window)
        };
        named(words, || "welcome-update-line".to_string())
    }

    /// What is put in each agent that is ready, in a small table, read from the agents' cards: whether Cursio is told when it waits, and
    /// whether it gets the skill and the note at the start of a session, and the file that is changed.
    fn table(&self) -> Div {
        let theme = self.theme;
        let cell = |text: &'static str, color: Hsla| div().flex_none().w(px(64.0)).text_size(px(12.0)).text_color(color).child(text);
        let head = div()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .pb(px(4.0))
            .text_size(px(11.0))
            .text_color(theme.text_faint)
            .child(div().flex_1().child(tr!("Agent")))
            .child(div().flex_none().w(px(64.0)).child(tr!("Watching")))
            .child(div().flex_none().w(px(64.0)).child(tr!("Skill")))
            .child(div().flex_none().w(px(64.0)).child(tr!("Note")));
        let mut table = div().flex_none().flex().flex_col().gap(px(6.0)).pt(px(8.0)).child(head);
        for gets in plan::plan(&self.rows, true).gets() {
            let slug = probe::slug(gets.agent.title(), String::new);
            let (watching, watching_color) =
                if gets.watching == plan::Watching::Writes { (tr!("yes"), theme.text) } else { (tr!("itself"), theme.text_dim) };
            let (skill, skill_color) = if gets.skill { (tr!("yes"), theme.text) } else { (tr!("no"), theme.text_faint) };
            let (note, note_color) = if gets.note { (tr!("yes"), theme.text) } else { (tr!("no"), theme.text_faint) };
            let place = if gets.place.is_empty() { String::new() } else { tail(&gets.place, 30) };
            table = table.child(named(
                div()
                    .flex()
                    .items_start()
                    .gap(px(controls::SM))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().text_size(px(12.5)).text_color(theme.text).child(gets.agent.title()))
                            .child(div().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(place)))
                            // Why no skill is written for it (the standing of its card's skills cell), under the place, for the agents that are not taught.
                            .children(gets.why_not_taught().map(|why| div().text_size(px(11.0)).text_color(theme.text_dim).child(tr!(why)))),
                    )
                    .child(cell(watching, watching_color))
                    .child(cell(skill, skill_color))
                    .child(cell(note, note_color)),
                move || format!("welcome-row-{slug}"),
            ));
        }
        named(table.child(div().pt(px(4.0)).text_size(px(12.0)).text_color(theme.text_dim).child(tr!(TABLE_NOTE))), || "welcome-table".to_string())
    }

    /// The press-down that shows the facts: "What exactly?".
    fn exactly_block(&self, cx: &mut Context<Self>) -> Div {
        let open = self.exactly;
        let mut button = widgets::button("welcome-exactly", tr!("What exactly?"), if open { Kind::Secondary } else { Kind::Quiet }, self.theme);
        // In a short window the button is `HIT` high, not 28: it is one of the things that must be in the first view.
        if self.short {
            button = button.h(px(controls::HIT));
        }
        let button = named(button.on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_exactly(cx))), || "welcome-exactly".to_string());
        // The button's own padding is pulled back so that its word starts where the text above it starts.
        div().flex_none().pt(px(self.gap(4.0, 8.0))).flex().flex_col().items_start().child(div().ml(px(-12.0)).child(button)).when(open, |column| {
            column.child(self.table())
        })
    }

    /// "Show how to install", for when no agent was found: one action, and the commands only after it. Nothing is run from here.
    fn install_block(&self, door: Option<AnyElement>, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let button = named(
            widgets::button("first-tab-install", tr!(firstrun::SHOW_HOW_TO_INSTALL), Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_install_lines(cx))),
            || "first-tab-install".to_string(),
        );
        // After an install that did not finish the door to its tab stands first in the row of the card's doors, and `Show how to install` after it (b5344).
        let doors = div().flex().flex_wrap().items_center().gap(px(8.0)).children(door).child(button);
        div().flex_none().pt(px(10.0)).flex().flex_col().items_start().child(doors).when(self.installing, |column| {
            column.child(self.install_lines(None, cx))
        })
    }

    /// For when some agents are here and some are not: one quiet line under the rows says which are not on this computer, and has "Install…", which shows how each of
    /// those is installed (the lines and the control of each that `install_block` has, for these agents only). Nothing is run from here. The line is wrapped as the sentences of the box are
    /// (`balance`): its lines are about as long as each other, and the second is not a short tail of names under a long first line.
    fn not_here_block(&self, not_here: &[Agent], window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let button = named(
            widgets::button("welcome-install-more", tr!("Install…"), if self.installing { Kind::Secondary } else { Kind::Quiet }, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_install_lines(cx))),
            || "welcome-install-more".to_string(),
        );
        let said = plan::not_here_line(not_here).unwrap_or_default();
        // The names of up to twelve agents are longer than the card, so the sentence is the card's width and wraps (in one row with the button it was one line that the card's edge cut, and
        // the button went under it); the button is under it, with its own padding pulled back so that its word starts where the sentence starts, as that of `What exactly?` does.
        div()
            .flex_none()
            .pt(px(self.gap(6.0, 12.0)))
            .flex()
            .flex_col()
            .items_start()
            .child(named(self.said_balanced(&said, body_room(design_width(window)), window).w_full(), || "welcome-not-here".to_string()))
            .child(div().flex_none().ml(px(-14.0)).child(button))
            .when(self.installing, |column| column.child(self.install_lines(Some(not_here), cx)))
    }

    /// How each agent is installed (those that `only` names, or every agent that has a way), under the action that shows them: its name with the one control that the Agents page has for a line,
    /// and the line whole under them. The control types the line into a new shell tab and leaves its Return to the person: nothing is run
    /// from here, and the controls are stops of the Tab key as the card's other buttons are. An agent that has no line for this system and whose
    /// card says where to look has those words in the box and no control: there is nothing to type.
    fn install_lines(&self, only: Option<&[Agent]>, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let wanted = firstrun::get_its().into_iter().filter(|(agent, _)| only.is_none_or(|only| only.contains(agent)));
        // Where the card comes back from is said FIRST, above the lines: it is about what a press of any of their controls does, and under twelve lines it was below the fold.
        div().flex_none().w_full().flex().flex_col().gap(px(10.0)).pt(px(10.0)).child(self.palette_clause()).children(wanted.map(|(agent, how)| {
            let slug = probe::slug(agent.title(), String::new);
            let id = format!("agent-install-terminal-{slug}");
            let name = id.clone();
            let title_id = format!("first-tab-install-name-{slug}");
            let note_id = format!("first-tab-install-note-{slug}");
            let control = match how {
                firstrun::GetIt::Line(line) => Some(named(
                    widgets::button(SharedString::from(id), tr!(firstrun::INSTALL_IN_A_TERMINAL), Kind::Quiet, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.type_in_new_tab(agent, line, cx))),
                    move || name,
                )),
                firstrun::GetIt::Words(_) => None,
            };
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_x(px(8.0))
                        .child(named(
                            div().flex_none().text_size(px(12.0)).text_color(theme.text_dim).child(agent.title()),
                            move || title_id,
                        ))
                        // The button's own padding is pulled back so that its word ends where the line's box ends; where the row is too
                        // narrow for the name and the word, the word goes under the name and starts where the name does (the name is
                        // never cut: at 300 pt it was "Claud...").
                        .children(control.map(|control| div().flex_none().mx(px(-14.0)).child(control))),
                )
                .child(command_box(&theme, how.text()))
                // What the line needs of the computer and does not say (dsh's npm line asks for a newer Node), as one plain sentence under it.
                .children(firstrun::install_note(agent).map(|note| {
                    named(div().min_w_0().text_size(px(11.5)).line_height(px(16.0)).text_color(theme.text_dim).child(SharedString::from(tr!(note))), move || note_id)
                }))
        }))
    }

    /// What the lines that install an agent say once, under them: where the card comes back from. One clause; the name of the palette's command is the palette's own word.
    fn palette_clause(&self) -> Div {
        named(div().min_w_0().text_size(px(11.5)).line_height(px(16.0)).text_color(self.theme.text_faint).child(SharedString::from(Self::palette_words())), || "welcome-install-back".to_string())
    }

    /// The words of that clause, which name the palette's command by the palette's own word (`Command::OpenWelcome`).
    fn palette_words() -> String {
        tr_f!("This screen comes back when the install ends, or from {command} in the command palette.", command = tr!(crate::palette::SET_UP_AGENTS))
    }

    /// What the one quiet line at the end of the body says: that macOS may ask for the four things that Cursio uses it for, later, and where they are told. The names and the page's title are the
    /// page's own (`settings_ui::permission_words`), so that the card and the page never name two sets. None in a window lower than `PERMISSIONS_FROM`, where the body has no room for one more line
    /// (the pins of `fix14_welcome_small` and `LOW_CARD` draw it to the point for what it holds) and the page is in Settings all the same, and none on Windows, which asks for none of the four.
    fn permissions_words(&self, window: &Window) -> Option<String> {
        if f32::from(crate::scale::viewport(window).height) < PERMISSIONS_FROM {
            return None;
        }
        let (names, page) = crate::settings_ui::permission_words()?;
        Some(tr_f!("Later macOS may ask to allow {names}. See {page} in Settings.", names = firstrun::and_list(&names), page = page))
    }

    /// The line itself, which is the link: it keeps the quiet ink of the card's other sentences, is wrapped as they are, and is underlined while the pointer is on it. A press opens the page, and the card stays.
    fn permissions_line(&self, words: &str, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let line = div()
            .id("welcome-permissions")
            .text_size(px(12.5))
            .line_height(px(self.gap(16.0, 18.0)))
            .text_color(theme.text_dim)
            .max_w(px(balance::width(window, words, 12.5, gpui_kit::FontWeight::NORMAL, body_room(design_width(window)))))
            .cursor_pointer()
            .hover(|style| style.underline())
            .child(SharedString::from(words.to_string()))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_permissions(cx)));
        let line = named(controls::key_stop(line, &self.permissions_focus, "welcome-permissions".to_string(), &theme), || "welcome-permissions".to_string());
        div().flex_none().pt(px(self.gap(6.0, 12.0))).flex().flex_col().items_start().child(line)
    }

    /// The line was pressed: the window opens the page of what macOS may ask for. The card is not closed by it, and nothing is set up.
    fn open_permissions(&mut self, cx: &mut Context<Self>) {
        cx.emit(WelcomeEvent::OpenPermissions);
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
        // The card stands 5 % down and is 90 % high; in a short window it takes what is left between two small margins.
        let (top, height) = if short {
            (8.0, f32::from(viewport.height) - 16.0)
        } else {
            ((f32::from(viewport.height) * 0.05).max(24.0), (f32::from(viewport.height) * 0.9).min(720.0))
        };
        let readiness = plan::readiness(&self.rows);
        let settled = !self.asking;
        let none = settled && readiness.none_found();
        // The install that the person ran from a card before this one did not finish: the agent is still not here (b5344). The card says so in place of the line of a person who has tried nothing, and has
        // the door to the tab where the install said what went wrong, and it stands at the foot of the window, off the lines that the tab has at its top.
        let install_failed = self.install_failed();
        let mut door = install_failed.and_then(|(_, tab)| tab).map(|tab| self.install_tab_door(tab, cx));
        // The update line is in the box of the switch when there is one, the window is not short and the list of agents above it is not so long
        // (`LONG_LIST`, `LOW_CARD`) that the box would be under the fold; otherwise it is in the foot.
        let steps = readiness.needs_sign_in.len() + readiness.found.len();
        let line_in_box = !short && settled && readiness.serves() && steps < LONG_LIST && !(steps >= 3 && height < LOW_CARD);
        let on_folders = self.folders.on_page();
        let foot_air = !line_in_box && !on_folders && foot_line_count(window) >= FOOT_AIR_FROM;
        let title = tr!("Welcome to Cursio");

        // The body, piece by piece: the child that "What exactly?" is, is remembered, for where the body goes when the table opens.
        // The marks stand in one row of the card, which is `WIDTH` wide and no wider than 94 % of the window.
        let (mark, mark_gap) = marks_fit(self.rows.len(), WIDTH.min(0.94 * f32::from(viewport.width)));
        let mut parts: Vec<AnyElement> =
            vec![div().flex_none().pt(px(if short { 0.0 } else { 4.0 })).child(self.marks(mark, mark_gap)).into_any_element()];
        if !settled {
            // The ring that turns says that it is being done and that nothing is stuck; the words are as they were.
            let looking = div().flex().items_center().gap(px(controls::SM)).child(self.ring("welcome-looking")).child(tr!(LOOKING));
            parts.push(self.line(looking).text_color(theme.text_dim).into_any_element());
        } else if let Some((agent, _)) = install_failed.filter(|_| none) {
            parts.push(self.line(plan::install_did_not_finish(agent)).into_any_element());
        } else if none {
            parts.push(self.line(plan::none_found()).into_any_element());
        } else if let Some(line) = plan::ready_line(&self.not_failed(&readiness.ready)) {
            parts.push(self.line(line).into_any_element());
        }
        // Some agents are here and the install of another did not finish: its line and its door stand under the line of those that are here. The door is in a row of its own, for as a child of the
        // column it was as wide as the card, a bar, and the doors of the card's others are as wide as their words.
        if let Some((agent, _)) = install_failed.filter(|_| !none) {
            parts.push(self.line(plan::install_did_not_finish(agent)).into_any_element());
            if let Some(door) = door.take() {
                parts.push(div().flex_none().pt(px(self.gap(4.0, 8.0))).flex().items_center().child(door).into_any_element());
            }
        }
        if settled {
            // Every agent that is here and not ready carries its one next step on its own row: first those that said they are signed out, then those that are only found,
            // and under the second the one sentence that says why they are not ready.
            let found = self.not_failed(&readiness.found);
            let rows: Vec<(Agent, Stand)> =
                readiness.needs_sign_in.iter().map(|agent| (*agent, Stand::SignIn)).chain(found.iter().map(|agent| (*agent, Stand::Found))).collect();
            if !rows.is_empty() {
                parts.push(self.agent_rows(&rows, readiness.ready.is_empty(), cx).into_any_element());
            }
            // The note is two lines in a card as narrow as a short window's and the body of that window has no line to spare for it: with two or three agents that are only found it pushed "What
            // exactly?" 45 to 90 points under the fold (b4946). A short window leaves it out of the body, and it is still said where it is wanted: the mark of each of those agents says it when it is pointed at.
            if !found.is_empty() && !self.short {
                let note = plan::found_note(found.len());
                let room = body_room(design_width(window));
                parts.push(self.said_balanced(&note, room, window).flex_none().pt(px(self.gap(4.0, 8.0))).into_any_element());
            }
        }
        // Where a Thread is offered on a PC and `node` was not found, one line says that the Thread needs Node.js and where to get it.
        if settled && let Some(line) = plan::node_line(&readiness, cfg!(windows), self.node_found) {
            parts.push(self.line(line).text_color(theme.text_dim).into_any_element());
        }
        for (_, why) in &self.failed {
            parts.push(
                div()
                    .flex_none()
                    .pt(px(8.0))
                    .text_size(px(12.5))
                    .line_height(px(18.0))
                    .text_color(theme.danger)
                    .child(SharedString::from(why.clone()))
                    .into_any_element(),
            );
        }
        if let Some(problem) = self.trouble.clone() {
            parts.push(
                div().flex_none().pt(px(8.0)).text_size(px(12.5)).text_color(theme.danger).child(SharedString::from(problem)).into_any_element(),
            );
        }
        if none {
            parts.push(self.install_block(door.take(), cx).into_any_element());
        }
        if settled && readiness.serves() {
            parts.push(self.switch_box(window, line_in_box, cx).into_any_element());
            self.exactly_at = parts.len();
            parts.push(self.exactly_block(cx).into_any_element());
        }
        // Some agents are here and some are not: one quiet line says which are not, and has the way to install them. It is the LAST of the body, in every window: it is about what is not here, and the choice
        // above it (the switch, "What exactly?", Continue) is what the first view is for. It stood under the rows and was left out of a window lower than 600 so as not to push them down (b4945); now a window
        // that cannot hold it has it under its fade, as it does for a third line to sign in.
        if settled && readiness.some_are_not_here() {
            parts.push(self.not_here_block(&readiness.not_here, window, cx).into_any_element());
        }
        if settled {
            parts.extend(self.moved_block());
        }
        // Three keys worth knowing, for a card that serves an agent and has nothing gone wrong on it: no failure, no list of keys that came along (one list of keys is enough), and a list of agents short enough to
        // leave the room (`LONG_LIST`), for the line is the end of a body that the rows of the agents fill first (`finish_keys`).
        let room = settled
            && !on_folders
            && readiness.serves()
            && steps < LONG_LIST
            && install_failed.is_none()
            && self.failed.is_empty()
            && self.trouble.is_none()
            && self.moved.is_empty();
        parts.extend(self.finish_keys_block(room, window));
        // What macOS may ask for later, said last of the body and only where the window has the room for one more line (`PERMISSIONS_FROM`).
        let permissions = if settled && !on_folders { self.permissions_words(window) } else { None };
        self.permissions_said = permissions.clone();
        if let Some(words) = permissions {
            parts.push(self.permissions_line(&words, window, cx).into_any_element());
        }
        let body = self.body().children(if on_folders { self.folders_parts(window, cx) } else { parts });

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
            .when(install_failed.is_none(), |this| this.items_start().pt(px(top)))
            // Where an install did not finish the card stands at the foot of the window (b5344): the tab that the install ran in has what it said at its top, three of its four lines were under the card.
            .when(install_failed.is_some(), |this| this.items_end().pb(px(top)))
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
                            .pb(px(if short { 2.0 } else { 12.0 }))
                            .flex()
                            .items_start()
                            .gap(px(TITLE_GAP))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(21.0))
                                    // In a short window the title's line is 26 high, not the 34 of the font's own: the head is what the
                                    // first view has to give back.
                                    .when(short, |title| title.line_height(px(26.0)))
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    // The words stand in a box of their own, as wide as `text-wrap: balance` makes them, so that Skip stays at the end of the head.
                                    .child(named(
                                        div().max_w(px(balance::width(
                                            window,
                                            title,
                                            21.0,
                                            gpui_kit::FontWeight::SEMIBOLD,
                                            if on_folders { body_room(design_width(window)) } else { title_room(window) },
                                        ))).child(title),
                                        || "welcome-title".to_string(),
                                    )),
                            )
                            // The word Skip is where the cross was, and does what Esc does: the one way to leave the card. It keeps the name of the cross, which the scripts and the scenes click, and, as the
                            // cross was, it is no stop of the Tab key (Esc is the keyboard's way, and the first stop is the switch). The page of folders has a Skip of its own in its foot, and no second
                            // one stands in its head.
                            .children((!on_folders).then(|| {
                                named(
                                    widgets::button("welcome-close", tr!("Skip"), Kind::Quiet, theme)
                                        .tab_stop(false)
                                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close(cx))),
                                    || "welcome-close".to_string(),
                                )
                            })),
                    )
                    .child(widgets::scrolling(body, &self.scroll).child(fades))
                    .child(if on_folders {
                        self.folders_foot(short, cx)
                    } else {
                        div()
                            .min_h(px(if short { 44.0 } else { 56.0 }))
                            .flex_none()
                            .px(px(controls::XL))
                            .when(foot_air, |foot| foot.py(px(FOOT_AIR)))
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(FOOT_GAP))
                            .when(!line_in_box, |foot| foot.child(div().flex_1().min_w_0().child(self.update_line(true, window))))
                            // Continue was pressed while the programs were still being asked: the same ring as the line under the marks says it is being done, and no second button is made for it.
                            .when(self.continue_when_heard, |foot| foot.child(self.ring("welcome-continue")))
                            .child(named(
                                widgets::button("welcome-next", tr!("Continue"), Kind::Primary, theme)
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

    /// The one clause under the install lines says where the card comes back from by the word of the palette's own command, so that a command that is renamed is renamed in it too.
    #[test]
    fn the_clause_under_the_install_lines_names_the_command_of_the_palette_by_its_own_title() {
        let clause = WelcomeView::palette_words();
        assert_eq!(crate::palette::Command::OpenWelcome.title(), crate::palette::SET_UP_AGENTS);
        assert!(clause.contains(crate::palette::SET_UP_AGENTS), "{clause}");
        assert!(!clause.contains("{command}"), "the hole is filled: {clause}");
    }

    #[test]
    fn the_end_of_a_long_path_is_what_the_table_shows_of_it() {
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
}
