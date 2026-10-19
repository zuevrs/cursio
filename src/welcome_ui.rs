//! The welcome: shown once, when Cursio is first opened, and again from the palette ("Set Up Agents"). Four steps, each of which
//! can be skipped: the agents on this Mac and how each one stands, with one button each (install it, sign in, set up its hooks) and
//! one for all of them; the look and the way of working (a colour scheme, where the tabs are, how agents start, what threads are given);
//! a first tab, in a folder, with an agent; and the keys that work from anywhere, which can be tried and changed here.
//!
//! Nothing is changed before a click, and a click on "Set up" (or on the one for every agent) shows what would change before
//! it asks to go on. The choices of the look and the keys are settings: each is written when it is clicked, as the settings window
//! writes it, and the settings have them all later. What the agents' programs say of themselves is asked in the background: the
//! window never waits for one.

use crate::agents;
use crate::assets;
use crate::config::{ChatTools, Config, TabsLayout, ThemeChoice};
use crate::config_edit::{Pick, Shortcut};
use crate::controls;
use crate::design::{self, Surface as _, Tone};
use crate::firstrun::{self, Experience, Found, Next, Phase, Probe, Row};
use crate::hotkey;
use crate::import::Source;
use crate::probe::{self, named};
use crate::settings_ui::{describe_key, presets};
use crate::speech::{self, Access};
use crate::theme::{Appearance, Theme, mix, schemes, to_hsla};
use crate::welcome::{self, Agent, Standing};
use crate::widgets::{self, Kind};
use futures::StreamExt as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use gpui_kit::{
    AnyElement, ClickEvent, ClipboardItem, Context, Div, EventEmitter, FocusHandle, Focusable, Hsla, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, Render, ScrollHandle, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Task, Window, div, relative,
};
use std::cell::Cell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

// These tests run in GPUI's test context, which the kit has only with its test support: the offscreen shape.
#[cfg(all(test, feature = "offscreen"))]
mod window_tests;

/// When what would change was put under an agent's button, and what the buttons that answer it do with a click. The button of
/// "Set up" is replaced by "Cancel" and "Apply" in the same place, so the second click of a double click on it lands on
/// "Apply", which writes the agent's settings file before a word of what was shown can have been read. The answer therefore
/// takes no click for a moment after it is shown, and none that is a repeat of a click within one gesture (a double click's
/// second).
#[derive(Clone, Copy, Debug, Default)]
struct Settling(Option<Instant>);

impl Settling {
    /// How long after it is shown the answer takes no click.
    const FOR: Duration = Duration::from_millis(600);

    /// The question is put in front of the person now.
    fn begin(&mut self, now: Instant) {
        self.0 = Some(now);
    }

    /// Whether a click at `now` is an answer to it. `clicks` is the place of the click in its gesture: 1 for a single click, 2
    /// for the second of a double click.
    fn takes(&self, now: Instant, clicks: usize) -> bool {
        clicks <= 1 && self.0.is_none_or(|at| now.saturating_duration_since(at) >= Self::FOR)
    }
}

/// What the banner above the agents offers: the one button for every agent that is here.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Everyone {
    /// No agent that is here has anything to set up.
    Nothing,
    /// A click shows what would change in each of these.
    Offer(Vec<Agent>),
    /// What would change is shown for this many: a click sets them up, and Cancel leaves them as they were.
    Agree(usize),
}

/// How many agents, in words.
fn agents_count(count: usize) -> String {
    if count == 1 { "1 agent".to_string() } else { format!("{count} agents") }
}

/// What the banner says once the one button was pressed: how many agents were set up, and how many had trouble.
fn finished_words(set_up: usize, trouble: usize) -> String {
    match (set_up, trouble) {
        (0, 0) => "Nothing was set up".to_string(),
        (set_up, 0) => format!("{} set up", agents_count(set_up)),
        (0, trouble) => format!("{} had trouble", agents_count(trouble)),
        (set_up, trouble) => format!("{} set up, {} had trouble", agents_count(set_up), agents_count(trouble)),
    }
}

/// What the welcome asks of the window.
pub enum WelcomeEvent {
    /// It was read: it is not to be shown again by itself.
    Done,
    /// It was read, and the settings are to be opened.
    Settings,
    /// macOS is to be asked now for the microphone and speech recognition.
    AllowVoice,
    /// An agent's own sign-in is to be started in a terminal tab (the welcome goes away for it, as it covers the window).
    SignIn(Agent),
    /// The first tab is to be opened, in this folder, with this line typed into it (none: a shell and nothing else).
    Start { folder: Option<PathBuf>, command: Option<String> },
    /// The settings of another terminal are to be read and offered, in the dialog that does it (the click was the word that
    /// they may be read).
    Import(Source),
    /// Settings that were picked here (a colour scheme, where the tabs are, how agents start, what chats are given): they are
    /// written and taken up at once, as the settings window's own picks are, in one write.
    Picks(Vec<Pick>),
    /// A shortcut is being recorded (or no longer is): the shortcuts that work from anywhere are put aside for as long as it is, so
    /// that a key that is one already reaches the welcome and is not taken by what it does.
    Recording(bool),
    /// The picture of a part of the screen is to be taken now, as the key for it would (the welcome goes away for it, as it covers
    /// the window).
    PointAtScreen,
    /// The dictation key went down, or came up: the pointer on the button that tries dictation is that key.
    VoiceKey(bool),
    /// The first tab is to be opened in this folder with a shell and nothing else, because no agent was found: the tab says so in
    /// a line, over its empty place, with one action that shows how to get an agent.
    StartBare { folder: Option<PathBuf> },
}

impl EventEmitter<WelcomeEvent> for WelcomeView {}

const WIDTH: f32 = 560.0;

/// The word on every button that tries something out (dictation, the picture of a part of the screen), so that one kind of button is
/// one word.
const TRY_IT: &str = "Try it";

/// What the foot of the card says on every step: where the choices of the welcome are had again.
const CHANGE_IN_SETTINGS: &str = "You can change all this in Settings";

/// What the welcome says once the agents were taught, and where it is taken away.
const TAUGHT: &str = "Done. The Set up switch of each agent, in Settings under Agents, takes it away";

/// Whether there is more of a body that scrolls above and below what it shows, from where it stands: how far it was taken up (an
/// offset is never above 0) and how far it can go.
fn edges_of(offset: f32, most: f32) -> (bool, bool) {
    let at = -offset;
    (at > 1.0, most - at > 1.0)
}

/// Fades over the top and the foot of the body where it goes on, from nothing to the card's own colour, so that a row that the edge
/// cuts is seen to go on and not to end there. They are painted after the body is laid out, in the frame that laid it out: what a view
/// reads of a scroll when it is built is the last frame's, and a click that makes the body longer would show no fade until the next
/// thing moved. `seen` keeps what was drawn, for `describe`.
fn edge_fades(scroll: ScrollHandle, card: Hsla, seen: Rc<Cell<Option<(bool, bool)>>>) -> AnyElement {
    gpui_kit::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (above, below) = edges_of(f32::from(scroll.offset().y), f32::from(scroll.max_offset().y));
            seen.set(Some((above, below)));
            let clear = Hsla { a: 0.0, ..card };
            let band = gpui_kit::size(bounds.size.width, px(28.0).min(bounds.size.height));
            let fade = |from: Hsla, to: Hsla| {
                gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(from, 0.0), gpui_kit::linear_color_stop(to, 1.0))
            };
            if above {
                window.paint_quad(gpui_kit::fill(gpui_kit::Bounds::new(bounds.origin, band), fade(card, clear)));
            }
            if below {
                let origin = gpui_kit::point(bounds.origin.x, bounds.bottom() - band.height);
                window.paint_quad(gpui_kit::fill(gpui_kit::Bounds::new(origin, band), fade(clear, card)));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// How the line under an agent's name is tinted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tint {
    Quiet,
    Good,
    Bad,
}

/// The one line under an agent's name, and how it is tinted: what its button writes, or how it stands. None for an agent that was
/// not found, which says that once, beside its name (the list says what to do about it, and its button says what it does).
fn row_detail(row: &Row) -> Option<(String, Tint)> {
    let place = if row.place.is_empty() { "its own settings".to_string() } else { row.place.clone() };
    let line = match (row.phase(), &row.hooks) {
        (Phase::NotFound, _) => return None,
        (Phase::NeedsSignIn, _) => {
            ("Signed out. Sign in opens its own sign-in in a terminal tab; Cursio does not see it.".to_string(), Tint::Quiet)
        }
        (_, Standing::Trouble(problem)) => (problem.clone(), Tint::Bad),
        (_, Standing::Done) => (format!("Set up in {place}. Take out puts it back"), Tint::Good),
        (_, Standing::Some(have, all)) => (format!("Partly set up ({have} of {all}). Set up adds the rest"), Tint::Quiet),
        (_, Standing::Untrusted) => ("Set up, but Codex does not trust it yet. Set up tells it to".to_string(), Tint::Quiet),
        (_, Standing::Old) => ("An older Cursio's extension is there. Set up replaces it".to_string(), Tint::Quiet),
        // What the button writes, and that what was there stays: the old note over the list, said where the button is.
        (_, Standing::Open) => (format!("Writes to {place} and keeps the old file"), Tint::Quiet),
        (_, Standing::Itself | Standing::Absent) => (row.agent.gives().to_string(), Tint::Quiet),
    };
    Some(line)
}

/// The command that installs an agent, in its box. It is shown, and never run from here.
fn command_box(theme: &Theme, line: &'static str) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .px(px(controls::SM))
        .py(px(5.0))
        .rounded(px(controls::RADIUS))
        .tone(theme, Tone::Sunken)
        .text_size(px(11.5))
        .text_color(theme.text)
        .truncate()
        .child(SharedString::from(line))
}

/// The end of a long path, the part that says where it is: `…/projects/cursio`.
fn tail(text: &str, most: usize) -> String {
    let count = text.chars().count();
    if count <= most {
        return text.to_string();
    }
    let end: String = text.chars().skip(count - (most - 1)).collect();
    format!("\u{2026}{end}")
}

/// The colour schemes offered as swatches, by their ids in `theme::schemes`: Cursio's own two, then well-known ones. Settings has
/// all of them.
const PRESETS: &[&str] = &["dark", "light", "tokyo-night", "catppuccin-mocha", "solarized-dark", "gruvbox-dark", "nord", "dracula"];

/// What a choice of colour is called.
fn theme_name(choice: ThemeChoice) -> String {
    match choice {
        ThemeChoice::Auto => "follows the system".to_string(),
        // A look that came from another terminal is not among the schemes: its own name is all there is.
        other => schemes::find(other.word()).map_or_else(|| other.word().to_string(), |scheme| scheme.name.to_string()),
    }
}

/// A window that is half of one look and half of another: the choice that follows the system.
fn halves_picture(left: &Theme, right: &Theme) -> Div {
    let (width, height) = presets::PICTURE;
    div()
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .overflow_hidden()
        .child(div().absolute().top_0().left_0().w(px(width / 2.0)).h(px(height)).overflow_hidden().child(scheme_picture(left)))
        .child(
            div()
                .absolute()
                .top_0()
                .right_0()
                .w(px(width / 2.0))
                .h(px(height))
                .overflow_hidden()
                .child(scheme_picture(right).absolute().top_0().left(px(-width / 2.0))),
        )
}

/// A card's picture of a colour scheme: a terminal in its colours, with a strip of tabs, a prompt, two lines of text and four of
/// the colours that programs draw in. Every fill is a whole colour, the tones the real parts have.
fn scheme_picture(look: &Theme) -> Div {
    let (width, height) = presets::PICTURE;
    let (bg, text) = (to_hsla(look.term.bg), to_hsla(look.term.fg));
    let line = move |x: f32, y: f32, w: f32, colour: Hsla| {
        div().absolute().left(relative(x)).top(relative(y)).w(relative(w)).h(relative(0.07)).rounded_full().bg(colour)
    };
    div()
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .overflow_hidden()
        .bg(bg)
        .child(div().absolute().top_0().left_0().w_full().h(relative(0.22)).bg(design::fill(look, Tone::Ground)))
        .child(div().absolute().left(relative(0.05)).top(relative(0.05)).w(relative(0.27)).h(relative(0.12)).rounded_full().bg(design::fill(look, Tone::Raised)))
        .child(div().absolute().left(relative(0.35)).top(relative(0.05)).w(relative(0.22)).h(relative(0.12)).rounded_full().bg(design::selected(look, Tone::Ground)))
        .child(line(0.08, 0.36, 0.16, look.accent))
        .child(line(0.28, 0.36, 0.42, mix(bg, text, 0.6)))
        .child(line(0.08, 0.52, 0.58, mix(bg, text, 0.45)))
        .children([1usize, 2, 3, 4].map(|ansi| {
            div()
                .absolute()
                .left(px(8.0 + (ansi - 1) as f32 * 11.0))
                .bottom(px(7.0))
                .size(px(7.0))
                .rounded_full()
                .bg(to_hsla(look.term.ansi[ansi]))
        }))
}

/// What the switch for the cockpit tools writes: the tools for threads at the level the Tools page has chosen (it is that page's own
/// switch for threads), and a checkpoint at each turn, so that a turn can be taken back. Off turns the tools off and leaves checkpoints
/// as they were unless they were explicitly on. What is already so is not written again.
pub(crate) fn cockpit_picks(config: &Config, on: bool) -> Vec<Pick> {
    let level = if on { ChatTools::of(config.tools.set) } else { ChatTools::None };
    let mut picks = Vec::new();
    if config.chat_tools() != level {
        picks.push(Pick::ChatTools(level));
    }
    // Threads keep checkpoints unless the config says no: turning the tools off does not turn that off, and writes it only where it was on by
    // a word of the person's own.
    if (on && config.checkpoints != Some(true)) || (!on && config.checkpoints == Some(true)) {
        picks.push(Pick::Checkpoints(on));
    }
    picks
}

/// What the cockpit tools are, in two lines: what the threads are given (or would be, were the switch turned on), and what the
/// checkpoints do.
fn cockpit_words(config: &Config) -> (&'static str, &'static str) {
    let level = if config.chat_tools() == ChatTools::None { ChatTools::of(config.tools.set) } else { config.chat_tools() };
    let tools = match level {
        ChatTools::None | ChatTools::Panes => "Threads may run agents in panes and use Cursio’s own browser",
        ChatTools::Read => "Threads may look at the panes, browser and project; nothing is changed",
        ChatTools::All => "Threads may also see the screen, use the mouse and keyboard, and commit, push and open pull requests",
    };
    let checkpoints = if config.checkpoints_in_chats() {
        "A checkpoint is kept at each turn, so a turn can be taken back"
    } else {
        "Turn it on to keep a checkpoint at each turn, so a turn can be taken back"
    };
    (tools, checkpoints)
}

/// What a shortcut is called in the words of `describe`.
fn shortcut_word(which: Shortcut) -> &'static str {
    match which {
        Shortcut::Window => "window",
        Shortcut::Agents => "agents",
        Shortcut::Dictation => "dictation",
        Shortcut::Region => "screen",
        Shortcut::NextWaiting => "next agent",
        Shortcut::QuickEntry => "quick entry",
    }
}

/// What another shortcut that is on already is, when it is this key: two cannot be the same, as the one that was set first would
/// never be heard again. The settings window says the same of the same keys.
fn clash(config: &Config, which: Shortcut, spec: &str) -> Option<&'static str> {
    let asked = hotkey::parse(spec).ok()?;
    [
        (Shortcut::Window, "Show Cursio", config.hotkey.enabled, &config.hotkey.key),
        (Shortcut::Dictation, "Dictation", config.voice.enabled, &config.voice.key),
        (Shortcut::Agents, "Answering agents", !config.rail.key.trim().is_empty(), &config.rail.key),
        (Shortcut::Region, "Pointing at the screen", config.region.enabled, &config.region.key),
        (Shortcut::NextWaiting, "Next agent that waits", !config.next_waiting.trim().is_empty(), &config.next_waiting),
        (Shortcut::QuickEntry, "Quick Entry", !config.quick_entry.key.trim().is_empty(), &config.quick_entry.key),
    ]
    .into_iter()
    .find(|(other, _, on, key)| *other != which && *on && hotkey::parse(key).ok() == Some(asked))
    .map(|(_, name, ..)| name)
}

/// One of the keys that work from anywhere, as the step lists them.
struct Key<'a> {
    which: Shortcut,
    /// What the scripts call it: `welcome-key-window`, `-rail`, `-voice`, `-region`.
    name: &'static str,
    /// Its place in the list, for the ids of its controls.
    ix: usize,
    title: &'static str,
    on: bool,
    spec: &'a str,
}

/// The steps: four, the one about the look being the second (it is where the settings of another terminal are offered, when one
/// left some on this Mac).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Agents,
    FirstTab,
    Hints,
    Look,
}

impl Step {
    /// What the step is called. Where another terminal left settings, the look keeps the name it had when that was all it was for
    /// (`others`), which scripts and people already know it by.
    fn title(self, others: bool) -> &'static str {
        match self {
            Step::Agents => "Your agents",
            Step::FirstTab => "Your first tab",
            Step::Hints => "From anywhere",
            Step::Look if others => "Bring your look along",
            Step::Look => "Look & workflow",
        }
    }

    fn line(self) -> &'static str {
        match self {
            Step::Agents => {
                "Coding agents on this Mac"
            }
            Step::FirstTab => "A folder and an agent",
            Step::Hints => "Keys that work from anywhere",
            Step::Look => {
                "How Cursio looks and works. Choices are saved as you click."
            }
        }
    }
}

pub struct WelcomeView {
    focus: FocusHandle,
    theme: Theme,
    config: Config,
    step: Step,
    /// The agents, as they stand: where each is, what it said of itself, how its hooks stand.
    rows: Vec<Row>,
    /// What was said of what a click did to an agent's hooks, and whether it went wrong.
    said: Vec<(Agent, Vec<String>, bool)>,
    /// The agents whose hooks were shown (what they would change) and wait for a second click to be set up.
    shown: Vec<(Agent, Vec<String>)>,
    /// When that was last done: the second click is not taken as a part of the first (see `Settling`).
    settling: Settling,
    /// Whether the one button for every agent has shown what would change in each (their lines are in `shown`, and the same button
    /// now applies them).
    everything: bool,
    /// How the one button for every agent ended: how many were set up, and how many had trouble.
    finished: Option<(usize, usize)>,
    /// The agents whose install command is shown, and was copied.
    installing: Vec<Agent>,
    /// The folders for the first tab, and which of them is chosen.
    folders: Vec<firstrun::Folder>,
    folder: usize,
    /// The agent for the first tab (none: a shell), and whether the person chose it (else it follows what is found).
    agent: Option<Agent>,
    agent_chosen: bool,
    /// Whether the programs are still being asked.
    asking: bool,
    /// Whether macOS lets Cursio listen.
    access: Access,
    scroll: ScrollHandle,
    _asking: Option<Task<()>>,
    /// The terminals that left settings on this Mac, by their files being there: none of them was opened.
    looks: Vec<crate::import::Found>,
    /// The programs that the chat form of an agent runs through (`npx`, the agent's own), as far as they are on this Mac.
    chat_found: HashSet<String>,
    /// What went wrong when a choice was written, until the next choice.
    trouble: Option<String>,
    /// The shortcut whose keys are being recorded, and why the keys last pressed cannot be it.
    recording: Option<Shortcut>,
    refused: Option<String>,
    /// What was said into the microphone while the welcome was open.
    heard: Option<String>,
    /// Whether the pointer is down on the button that tries dictation.
    testing: bool,
    /// Whether the user chose "not now" on the offer to teach the agents about Cursio.
    teach_dismissed: bool,
    /// Whether the user clicked yes on the offer to teach the agents about Cursio in this session.
    teach_done: bool,
    /// Where skills, agent folders and the "not now" marker live when running against a folder (real Mac or test).
    teach_storage: Option<(crate::library::Library, crate::library::Folders, PathBuf)>,
    /// Whether the first tab's step, which says no agent was found, shows how each agent is installed.
    first_tab_install: bool,
    /// Whether the body had more above and below what it showed, when it was last drawn: what the fades at its edges say (none yet).
    edges_seen: Rc<Cell<Option<(bool, bool)>>>,
}

/// What the welcome shows of this Mac, looked at once when it opens: the agents and how each stands, the folders for a first tab,
/// the terminals that left settings, what macOS says of the microphone, and which of the programs that a chat runs through are here.
struct Facts {
    rows: Vec<Row>,
    folders: Vec<firstrun::Folder>,
    looks: Vec<crate::import::Found>,
    access: Access,
    chat_found: HashSet<String>,
    teach_dismissed: bool,
    teach_storage: Option<(crate::library::Library, crate::library::Folders, PathBuf)>,
}

impl Facts {
    fn here() -> Facts {
        let data_dir = crate::config::data_dir();
        Facts {
            rows: firstrun::rows(),
            folders: firstrun::folders_now(),
            looks: crate::import::found(),
            access: speech::access(),
            chat_found: agents::installed(&firstrun::chat_programs(), &agents::search_dirs()),
            teach_dismissed: welcome::teach_dismissed_in(&data_dir),
            teach_storage: Some((crate::library::Library::current(), crate::library::Folders::current(), data_dir)),
        }
    }
}

impl WelcomeView {
    pub fn new(config: &Config, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut view = Self::with(config, theme, Facts::here(), window, cx);
        view.ask(cx);
        view
    }

    /// The welcome over the facts it is given: nothing of this Mac is looked at, and no program is asked (a test gives its own).
    fn with(config: &Config, theme: Theme, facts: Facts, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let agent = firstrun::default_agent(&facts.rows);
        let view = WelcomeView {
            focus: cx.focus_handle(),
            theme,
            config: config.clone(),
            step: Step::Agents,
            rows: facts.rows,
            said: Vec::new(),
            shown: Vec::new(),
            settling: Settling::default(),
            everything: false,
            finished: None,
            installing: Vec::new(),
            folders: facts.folders,
            folder: 0,
            agent,
            agent_chosen: false,
            asking: false,
            access: facts.access,
            scroll: ScrollHandle::new(),
            _asking: None,
            looks: facts.looks,
            chat_found: facts.chat_found,
            trouble: None,
            recording: None,
            refused: None,
            heard: None,
            testing: false,
            teach_dismissed: facts.teach_dismissed,
            teach_done: false,
            teach_storage: facts.teach_storage,
            first_tab_install: false,
            edges_seen: Rc::new(Cell::new(None)),
        };
        window.focus(&view.focus, cx);
        view
    }

    /// The steps in their order.
    fn steps(&self) -> Vec<Step> {
        vec![Step::Agents, Step::Look, Step::FirstTab, Step::Hints]
    }

    /// Something said that a choice could not be written (the file could not be, or was not as it should be).
    pub fn fail(&mut self, problem: String, cx: &mut Context<Self>) {
        self.trouble = Some(problem);
        cx.notify();
    }

    fn number(&self, step: Step) -> usize {
        self.steps().iter().position(|known| *known == step).map_or(1, |at| at + 1)
    }

    fn after(&self, step: Step) -> Option<Step> {
        let steps = self.steps();
        steps.iter().position(|known| *known == step).and_then(|at| steps.get(at + 1)).copied()
    }

    fn before(&self, step: Step) -> Option<Step> {
        let steps = self.steps();
        steps.iter().position(|known| *known == step).and_then(|at| at.checked_sub(1)).and_then(|at| steps.get(at)).copied()
    }

    /// Asks the programs what they say of themselves, in the background: what comes is taken in as it comes.
    fn ask(&mut self, cx: &mut Context<Self>) {
        let (tell, mut told) = futures::channel::mpsc::unbounded();
        firstrun::probe_in_background(&self.rows, move |found| {
            let _ = tell.unbounded_send(found);
        });
        self.asking = true;
        self._asking = Some(cx.spawn(async move |this, cx| {
            while let Some(found) = told.next().await {
                let last = found == Found::Done;
                if this.update(cx, |this, cx| this.heard(found, cx)).is_err() || last {
                    break;
                }
            }
        }));
    }

    /// What a program said of itself. The rows stay where they are: one that moved under the pointer would be clicked by mistake.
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
            Found::Done => self.asking = false,
        }
        if !self.agent_chosen {
            self.agent = firstrun::default_agent(&self.rows);
        }
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme != theme {
            self.theme = theme;
            cx.notify();
        }
    }

    /// The keys of the config now.
    pub fn show(&mut self, config: &Config, cx: &mut Context<Self>) {
        self.config = config.clone();
        cx.notify();
    }

    /// What macOS said about the microphone may have changed.
    pub fn refresh_access(&mut self, cx: &mut Context<Self>) {
        let access = speech::access();
        if access != self.access {
            self.access = access;
            cx.notify();
        }
    }

    pub fn take_keyboard(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        window.focus(&self.focus, cx);
    }

    /// What the welcome says, for tests.
    pub fn describe(&self) -> String {
        let mut out = String::from("welcome: open\n");
        out.push_str(&format!("  step: {} of {} ({})\n", self.number(self.step), self.steps().len(), self.step.title(!self.looks.is_empty())));
        out.push_str(&format!("  footer: {CHANGE_IN_SETTINGS}\n"));
        // What the fades at the edges of the body say, as the last frame drew them.
        match self.edges_seen.get() {
            Some((true, true)) => out.push_str("  scroll: more above and below\n"),
            Some((true, false)) => out.push_str("  scroll: more above\n"),
            Some((false, true)) => out.push_str("  scroll: more below\n"),
            _ => {}
        }
        match self.step {
            Step::Agents => self.describe_agents(&mut out),
            Step::FirstTab => self.describe_first_tab(&mut out),
            Step::Hints => self.describe_hints(&mut out),
            Step::Look => self.describe_look(&mut out),
        }
        out
    }

    fn describe_look(&self, out: &mut String) {
        let config = &self.config;
        out.push_str(&format!("  theme: {}\n", theme_name(config.theme)));
        out.push_str(&format!("  tabs: {}\n", if config.tabs == TabsLayout::Vertical { "vertical" } else { "horizontal" }));
        out.push_str(&format!("  agents start as: {}\n", self.experience_words()));
        out.push_str(&format!(
            "  cockpit tools: {}, checkpoints {}\n",
            if config.chat_tools() == ChatTools::None { "off".to_string() } else { format!("on ({})", config.chat_tools().word()) },
            if config.checkpoints_in_chats() { "on" } else { "off" }
        ));
        if let Some(problem) = &self.trouble {
            out.push_str(&format!("  trouble: {problem}\n"));
        }
        for found in &self.looks {
            out.push_str(&format!(
                "  terminal: {} ({}) [Look at it]\n",
                found.source.title(),
                crate::install::shown(&found.path)
            ));
        }
        if !self.looks.is_empty() {
            out.push_str("  nothing of them has been read\n");
        }
    }

    /// How the agents that could be told to start as a chat start, in words (for the screen and for tests).
    fn experience_words(&self) -> String {
        let capable = self.capable();
        let names: Vec<&str> = capable.iter().map(|agent| agent.title()).collect();
        match firstrun::experience(&self.config, &capable) {
            None => "no agent here can run as a thread".to_string(),
            Some(Experience::Chat) => format!("thread ({})", names.join(", ")),
            Some(Experience::Terminal) => format!("terminal ({})", names.join(", ")),
            Some(Experience::Mixed) => format!("a mix ({})", names.join(", ")),
        }
    }

    /// The agents that a choice of how agents start is about: here, with a chat form that can run.
    fn capable(&self) -> Vec<Agent> {
        firstrun::chat_capable(&self.rows, &self.chat_found)
    }

    fn describe_agents(&self, out: &mut String) {
        if let Some((set_up, trouble)) = self.finished {
            out.push_str(&format!("  all found agents: {}\n", finished_words(set_up, trouble)));
        }
        match self.everyone() {
            Everyone::Nothing => {}
            Everyone::Offer(agents) => {
                out.push_str(&format!("  all found agents: {} can be set up [Set up all]\n", agents_count(agents.len())))
            }
            Everyone::Agree(count) => out.push_str(&format!(
                "  all found agents: nothing written yet, {} would be set up [Cancel] [Apply to all]\n",
                agents_count(count)
            )),
        }
        if firstrun::none_found(&self.rows, self.asking) {
            out.push_str(&format!("  none: {}\n", firstrun::NONE_FOUND_LIST));
        }
        if firstrun::teach_is_asked(&self.rows, self.teach_dismissed) {
            let name = crate::settings_ui::teach_page::TEACH;
            if self.teach_done || self.config.tell_agents {
                out.push_str(&format!("  teach: {name}: {TAUGHT}\n"));
            } else {
                out.push_str(&format!("  teach: {name} [Not now] [Yes]\n    {}\n", self.teach_line()));
            }
        }
        for row in &self.rows {
            let hooks = match &row.hooks {
                Standing::Absent => "not on this Mac".to_string(),
                Standing::Open => "can be set up".to_string(),
                Standing::Some(have, all) => format!("partly set up ({have} of {all})"),
                Standing::Untrusted => "set up, not trusted yet".to_string(),
                Standing::Old => "an older extension".to_string(),
                Standing::Done => format!("set up in {}", row.place),
                Standing::Itself => "needs nothing".to_string(),
                Standing::Trouble(problem) => format!("trouble: {problem}"),
            };
            let shown = self.shown.iter().any(|(agent, _)| *agent == row.agent);
            let button = match row.next() {
                Next::Install => firstrun::SHOW_COMMAND,
                Next::SignIn => "Sign in",
                Next::Hooks if shown => "Apply",
                Next::Hooks => "Set up",
                Next::TakeOut => "Take out",
                Next::Nothing => "",
            };
            let button = if button.is_empty() { String::new() } else { format!(" [{button}]") };
            // What is drawn of an agent that is not here is "not found" and nothing else: so is what is said.
            let standing = if row.phase() == Phase::NotFound { String::new() } else { format!(", {hooks}") };
            out.push_str(&format!("  {}: {}{standing}{button}\n", row.agent.title(), row.phase().word()));
            if let Probe::Answered { version: Some(version), .. } = &row.probe {
                out.push_str(&format!("    version: {version}\n"));
            }
            if self.installing.contains(&row.agent) {
                out.push_str(&format!("    install: {}\n", firstrun::install_line(row.agent).unwrap_or("")));
                out.push_str("    [Open in Terminal] runs it in a new tab\n");
            }
            if let Some((_, lines)) = self.shown.iter().find(|(agent, _)| *agent == row.agent) {
                for line in lines {
                    out.push_str(&format!("    would: {line}\n"));
                }
            }
            if let Some((_, lines, bad)) = self.said.iter().find(|(agent, ..)| *agent == row.agent) {
                for line in lines {
                    out.push_str(&format!("    {}: {line}\n", if *bad { "trouble" } else { "said" }));
                }
            }
        }
        if self.asking {
            out.push_str("  still asking the programs\n");
        }
    }

    fn describe_first_tab(&self, out: &mut String) {
        for (ix, folder) in self.folders.iter().enumerate() {
            let chosen = if ix == self.folder { " [chosen]" } else { "" };
            out.push_str(&format!("  folder: {} ({}){chosen}\n", folder.label, crate::install::shown(&folder.path)));
        }
        if firstrun::none_found(&self.rows, self.asking) {
            out.push_str(&format!("  start: {} [{}]\n", self.start_says(), firstrun::SHOW_HOW_TO_INSTALL));
            if self.first_tab_install {
                for (agent, line) in firstrun::install_lines() {
                    out.push_str(&format!("    install: {}: {line}\n", agent.title()));
                }
            }
            return;
        }
        for row in self.rows.iter().filter(|row| row.here) {
            let chosen = if self.agent == Some(row.agent) { " [chosen]" } else { "" };
            out.push_str(&format!("  agent: {}{chosen}\n", row.agent.title()));
        }
        out.push_str(&format!("  agent: a shell{}\n", if self.agent.is_none() { " [chosen]" } else { "" }));
        out.push_str(&format!("  start: {}\n", self.start_says()));
    }

    fn describe_hints(&self, out: &mut String) {
        let config = &self.config;
        if config.voice.enabled {
            out.push_str(&format!(
                "  dictation: {}\n",
                match &self.access {
                    Access::Ready => "allowed".to_string(),
                    Access::Undecided => "macOS has not been asked yet".to_string(),
                    Access::Refused(why) => format!("refused: {why}"),
                }
            ));
        }
        out.push_str(&format!(
            "  keys: window {}, agents {}, dictation {}, screen {}\n",
            describe_key(config.hotkey.enabled, &config.hotkey.key),
            describe_key(!config.rail.key.trim().is_empty(), &config.rail.key),
            describe_key(config.voice.enabled, &config.voice.key),
            describe_key(config.region.enabled, &config.region.key),
        ));
        if let Some(which) = self.recording {
            let refused = self.refused.as_ref().map(|why| format!(" (refused: {why})")).unwrap_or_default();
            out.push_str(&format!("  recording: {}{refused}\n", shortcut_word(which)));
        }
        if let Some(problem) = &self.trouble {
            out.push_str(&format!("  trouble: {problem}\n"));
        }
        if config.voice.enabled && self.access == Access::Ready {
            out.push_str(&format!("  dictation can be tried [{TRY_IT}]{}\n", if self.testing { " (listening)" } else { "" }));
        }
        out.push_str(&format!("  the screen can be tried [{TRY_IT}]\n"));
        if let Some(words) = &self.heard {
            out.push_str(&format!("  heard: \"{words}\"\n"));
        }
    }

    // ---- what a click does ---------------------------------------------------

    fn go(&mut self, step: Step, cx: &mut Context<Self>) {
        // A key that was being recorded is left as it was: the keys of the next step are not for it.
        self.stop_recording(cx);
        // What went wrong with a choice is said where it was made.
        self.trouble = None;
        self.step = step;
        // Each step is read from its top.
        self.scroll = ScrollHandle::new();
        cx.notify();
    }

    /// The button of the step that says "go on": the next step, or the first tab, or the end.
    fn primary(&mut self, cx: &mut Context<Self>) {
        match self.step {
            Step::Agents | Step::Look => {
                if let Some(next) = self.after(self.step) {
                    self.go(next, cx);
                }
            }
            Step::FirstTab => self.start(cx),
            Step::Hints => cx.emit(WelcomeEvent::Done),
        }
    }

    /// Opens the first tab: in the folder that is chosen, with the agent that is chosen started in it.
    fn start(&mut self, cx: &mut Context<Self>) {
        let folder = self.folders.get(self.folder).map(|folder| folder.path.clone());
        // With no agent found the tab is a shell that says so (the step said it would be), not a bare prompt.
        if firstrun::none_found(&self.rows, self.asking) {
            cx.emit(WelcomeEvent::StartBare { folder });
            return;
        }
        let command = self.agent.map(|agent| firstrun::start_line(agent, &self.config));
        cx.emit(WelcomeEvent::Start { folder, command });
    }

    /// A click on Show how to install, on the step that says no agent was found: the lines that install each agent are shown, or
    /// put away again. Nothing is run and nothing is copied.
    fn toggle_install_lines(&mut self, cx: &mut Context<Self>) {
        self.first_tab_install = !self.first_tab_install;
        cx.notify();
    }

    /// A click on Install: the command is shown and copied. It is never run from here.
    fn install(&mut self, agent: Agent, cx: &mut Context<Self>) {
        if let Some(line) = firstrun::install_line(agent) {
            cx.write_to_clipboard(ClipboardItem::new_string(line.to_string()));
            if !self.installing.contains(&agent) {
                self.installing.push(agent);
            }
        }
        cx.notify();
    }

    /// A click on Sign in: the agent's own sign-in goes to a terminal tab, and what was known of it is forgotten, so that
    /// the next look at the agents asks again.
    fn sign_in(&mut self, agent: Agent, cx: &mut Context<Self>) {
        firstrun::forget(agent);
        cx.emit(WelcomeEvent::SignIn(agent));
    }

    /// A click on the hooks button: the first shows what would change, the second does it. `clicks` is the place of the click in
    /// its gesture (see `Settling`): a second click that comes with the first is not the answer to what was just shown.
    fn hooks(&mut self, agent: Agent, clicks: usize, cx: &mut Context<Self>) {
        let now = Instant::now();
        if let Some(at) = self.shown.iter().position(|(shown, _)| *shown == agent) {
            if !self.settling.takes(now, clicks) {
                return;
            }
            self.shown.remove(at);
            self.change(agent, false);
            self.look_again();
        } else if self.preview(agent) {
            self.settling.begin(now);
        }
        self.tidy();
        cx.notify();
    }

    /// Puts what setting an agent up would change in front of the person (nothing is written), in place of what was shown or said
    /// of it before. What cannot be read is told, and nothing is offered to be done to it. Whether there is something to agree to.
    fn preview(&mut self, agent: Agent) -> bool {
        let (mut lines, problem) = welcome::would_set_up(agent);
        self.said.retain(|(said_of, ..)| *said_of != agent);
        self.shown.retain(|(shown, _)| *shown != agent);
        match problem {
            Some(problem) => {
                lines.push(problem);
                self.said.push((agent, lines, true));
                false
            }
            None => {
                self.shown.push((agent, lines));
                true
            }
        }
    }

    /// What is shown for the one button for every agent is over when nothing is shown any more, however it came to be so.
    fn tidy(&mut self) {
        if self.shown.is_empty() {
            self.everything = false;
        }
    }

    /// A click on Cancel, under what would change: not one that is the second of the click that showed it (see `Settling`).
    fn cancel(&mut self, agent: Agent, clicks: usize, cx: &mut Context<Self>) {
        if !self.settling.takes(Instant::now(), clicks) {
            return;
        }
        self.shown.retain(|(shown, _)| *shown != agent);
        self.tidy();
        cx.notify();
    }

    /// A click on Take out: what was set up is put back.
    fn take_out(&mut self, agent: Agent, cx: &mut Context<Self>) {
        self.shown.retain(|(shown, _)| *shown != agent);
        self.tidy();
        self.change(agent, true);
        self.look_again();
        cx.notify();
    }

    /// What the one button for every agent offers now.
    fn everyone(&self) -> Everyone {
        let shown = if self.everything { self.shown.len() } else { 0 };
        if shown > 0 {
            return Everyone::Agree(shown);
        }
        let targets = firstrun::bulk_targets(&self.rows);
        if targets.is_empty() { Everyone::Nothing } else { Everyone::Offer(targets) }
    }

    /// A click on the button for every agent: the first shows what would change in each one that is here and can be set up (what
    /// the agents' own buttons show, for all of them, and nothing is written), the second sets up the ones that are still shown,
    /// each with its file kept beside it. `clicks` is the place of the click in its gesture (see `Settling`).
    fn set_up_all(&mut self, clicks: usize, cx: &mut Context<Self>) {
        let now = Instant::now();
        if self.everything && !self.shown.is_empty() {
            if !self.settling.takes(now, clicks) {
                return;
            }
            let agents: Vec<Agent> = self.shown.drain(..).map(|(agent, _)| agent).collect();
            let set_up = agents.iter().filter(|agent| self.change(**agent, false)).count();
            self.look_again();
            self.everything = false;
            self.finished = Some((set_up, agents.len() - set_up));
        } else {
            let mut offered = false;
            for agent in firstrun::bulk_targets(&self.rows) {
                offered |= self.preview(agent);
            }
            self.everything = offered;
            self.finished = None;
            if offered {
                self.settling.begin(now);
            }
        }
        cx.notify();
    }

    /// A click on Cancel in the banner: nothing was written, and what was shown goes away.
    fn cancel_all(&mut self, clicks: usize, cx: &mut Context<Self>) {
        if !self.settling.takes(Instant::now(), clicks) {
            return;
        }
        self.shown.clear();
        self.tidy();
        cx.notify();
    }

    /// A click on Yes on "Teach my agents about Cursio": links the cursio skill and installs the session hook for
    /// every agent on this Mac that reads skills, and turns `tell_agents` on.
    fn teach_yes(&mut self, cx: &mut Context<Self>) {
        if let Some((library, folders, _)) = &self.teach_storage {
            let mut agents: Vec<crate::library::Agent> = crate::settings_ui::teach_page::teach_here_in(library, folders);
            for row in &self.rows {
                if row.here
                    && let Some(who) = row.agent.library_agent()
                    && !agents.contains(&who)
                {
                    let _ = std::fs::create_dir_all(folders.folder(who));
                    agents.push(who);
                }
            }
            let _ = crate::settings_ui::teach_page::teach_apply(library, folders, false, &agents);
            for row in &mut self.rows {
                if let Some(who) = row.agent.library_agent()
                    && agents.contains(&who)
                    && row.agent != Agent::Omp
                {
                    let (hooked, place) = crate::install::hooked_in_folder(row.agent.word(), folders.folder(who));
                    if matches!(hooked, crate::install::Hooked::Yes) {
                        row.hooks = Standing::Done;
                        row.place = place;
                    }
                }
            }
        }
        self.teach_done = true;
        let was_on = self.config.tell_agents;
        self.config.tell_agents = true;
        if !was_on {
            self.pick(vec![Pick::TellAgents(true)], cx);
        } else {
            cx.notify();
        }
    }

    /// A click on Not now on "Teach my agents about Cursio": remembers the choice so it is not asked again.
    fn teach_not_now(&mut self, cx: &mut Context<Self>) {
        if let Some((_, _, data_dir)) = &self.teach_storage {
            welcome::dismiss_teach_in(data_dir);
        }
        self.teach_dismissed = true;
        cx.notify();
    }

    /// A click on Open in Terminal, under the command that installs an agent: the command is typed into a new tab and run there,
    /// where it is all to be seen (the welcome goes away for it, as it covers the window). Only this click runs it.
    fn install_run(&mut self, agent: Agent, cx: &mut Context<Self>) {
        if let Some(line) = firstrun::install_line(agent) {
            cx.emit(WelcomeEvent::Start { folder: None, command: Some(line.to_string()) });
        }
    }

    /// Sets an agent up, or takes it out, and keeps what was said of it. Whether it went well.
    fn change(&mut self, agent: Agent, take_out: bool) -> bool {
        let (lines, problem) = if take_out { welcome::take_out(agent) } else { welcome::set_up(agent) };
        self.said.retain(|(said_of, ..)| *said_of != agent);
        match problem {
            Some(problem) => {
                let mut lines = lines;
                lines.push(problem);
                self.said.push((agent, lines, true));
                false
            }
            None => {
                self.said.push((agent, lines, false));
                true
            }
        }
    }

    /// How the hooks stand now, after a change.
    fn look_again(&mut self) {
        for entry in welcome::look() {
            if let Some(row) = self.rows.iter_mut().find(|row| row.agent == entry.agent) {
                row.hooks = entry.standing;
                row.place = entry.place;
            }
        }
    }

    /// A choice made here is a setting: it is written the way the settings window writes it, all that it comes to in one write. For
    /// a choice that is so already there is nothing to write, and nothing is asked of the window.
    fn pick(&mut self, picks: Vec<Pick>, cx: &mut Context<Self>) {
        if picks.is_empty() {
            return;
        }
        self.trouble = None;
        cx.emit(WelcomeEvent::Picks(picks));
        cx.notify();
    }

    /// A click on a colour scheme: the window is dressed in it at once.
    fn choose_theme(&mut self, choice: ThemeChoice, cx: &mut Context<Self>) {
        if self.config.theme != choice {
            self.pick(vec![Pick::Theme(choice)], cx);
        }
    }

    /// A click on where the tabs are to be.
    fn choose_tabs(&mut self, layout: TabsLayout, cx: &mut Context<Self>) {
        if self.config.tabs != layout {
            self.pick(vec![Pick::Tabs(layout)], cx);
        }
    }

    /// A click on how agents start: every agent that can be told is, as a chat that Cursio draws or in its own screen.
    fn choose_experience(&mut self, chat: bool, cx: &mut Context<Self>) {
        let picks = firstrun::experience_picks(&self.config, &self.capable(), chat);
        self.pick(picks, cx);
    }

    /// The switch for the cockpit tools.
    fn cockpit(&mut self, on: bool, cx: &mut Context<Self>) {
        let picks = cockpit_picks(&self.config, on);
        self.pick(picks, cx);
    }

    // ---- the keys ------------------------------------------------------------

    /// A click on a key: the next keys pressed are the shortcut. A second click on it leaves it as it was.
    fn record(&mut self, which: Shortcut, window: &mut Window, cx: &mut Context<Self>) {
        if self.recording == Some(which) {
            self.stop_recording(cx);
            return;
        }
        let begun = self.recording.is_none();
        self.recording = Some(which);
        self.refused = None;
        self.trouble = None;
        // The keys are for the welcome: not for anything else that may have had the keyboard.
        window.focus(&self.focus, cx);
        if begun {
            cx.emit(WelcomeEvent::Recording(true));
        }
        cx.notify();
    }

    fn stop_recording(&mut self, cx: &mut Context<Self>) {
        if self.recording.take().is_some() {
            self.refused = None;
            cx.emit(WelcomeEvent::Recording(false));
            cx.notify();
        }
    }

    /// A key was pressed while a shortcut is being recorded: Esc leaves it as it was, Backspace turns it off, and any other that can
    /// be a shortcut, and is not another one's already, is the new one.
    fn record_key(&mut self, which: Shortcut, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let held = &stroke.modifiers;
        let bare = !held.control && !held.alt && !held.shift && !held.platform;
        match stroke.key.as_str() {
            "escape" if bare => self.stop_recording(cx),
            "backspace" | "delete" if bare => {
                self.stop_recording(cx);
                self.pick(vec![Pick::Shortcut(which, None)], cx);
            }
            key => match hotkey::spec_for(key, held.control, held.alt, held.shift, held.platform) {
                Err(why) => {
                    self.refused = Some(why);
                    cx.notify();
                }
                Ok(spec) => {
                    if let Some(other) = clash(&self.config, which, &spec) {
                        self.refused = Some(format!("{other} uses that already"));
                        cx.notify();
                        return;
                    }
                    // Put right again before the pick is heard, so that the new key is the one that is taken up.
                    self.stop_recording(cx);
                    self.pick(vec![Pick::Shortcut(which, Some(spec))], cx);
                }
            },
        }
    }

    /// The pointer went down on the button that tries dictation, or came up (on it or off it): that is the dictation key going down
    /// and up, as a key that is held does. An up with no down before it is not heard.
    fn test_voice(&mut self, down: bool, cx: &mut Context<Self>) {
        if self.testing == down {
            return;
        }
        self.testing = down;
        cx.emit(WelcomeEvent::VoiceKey(down));
        cx.notify();
    }

    /// A click on the button that tries pointing at the screen.
    fn try_region(&mut self, cx: &mut Context<Self>) {
        self.stop_recording(cx);
        cx.emit(WelcomeEvent::PointAtScreen);
    }

    /// What was said into the microphone (the key was held, or the button for it): it is shown here, where the welcome is, and not typed
    /// into the pane that is under it.
    pub fn dictated(&mut self, words: &str, cx: &mut Context<Self>) {
        let words = words.trim();
        if !words.is_empty() {
            self.heard = Some(words.to_string());
            cx.notify();
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => {
                cx.emit(WelcomeEvent::Done);
                cx.stop_propagation();
            }
            "enter" => {
                self.primary(cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    // ---- the pieces ----------------------------------------------------------

    fn section(&self, title: &'static str) -> Div {
        div()
            .flex_none()
            .pt(px(controls::LG))
            .pb(px(controls::XS))
            .text_size(px(13.0))
            .line_height(px(18.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(self.theme.text)
            .child(title)
    }

    fn note(&self, text: impl Into<SharedString>) -> Div {
        div().flex_none().py(px(4.0)).text_size(px(12.0)).text_color(self.theme.text_dim).child(text.into())
    }

    /// The container of a step's body: it scrolls when the step is longer than the card.
    fn body(&self) -> Stateful<Div> {
        div()
            .id("welcome-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(controls::XL))
            .pb(px(12.0))
            .flex()
            .flex_col()
    }

    /// The button of an agent's row: the one thing to be done next, or two when what would change is shown and is to be agreed to.
    fn button(&self, ix: usize, row: &Row, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        let agent = row.agent;
        let slug = probe::slug(agent.title(), String::new);
        let one = |button: gpui_kit::AnyElement| Some(div().pt(px(1.0)).child(button).into_any_element());
        match row.next() {
            Next::Nothing => None,
            Next::Install => one(
                named(
                    widgets::button(("install", ix), firstrun::SHOW_COMMAND, Kind::Secondary, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.install(agent, cx))),
                    move || format!("install-{slug}"),
                )
                .into_any_element(),
            ),
            Next::SignIn => one(
                named(
                    widgets::button(("sign-in", ix), "Sign in", Kind::Secondary, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.sign_in(agent, cx))),
                    move || format!("sign-in-{slug}"),
                )
                .into_any_element(),
            ),
            Next::TakeOut => one(
                named(
                    widgets::button(("take-out", ix), "Take out", Kind::Quiet, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.take_out(agent, cx))),
                    move || format!("take-out-{slug}"),
                )
                .into_any_element(),
            ),
            Next::Hooks if self.shown.iter().any(|(shown, _)| *shown == agent) => {
                let cancel = named(
                    widgets::button(("cancel", ix), "Cancel", Kind::Quiet, theme)
                        .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| this.cancel(agent, event.click_count(), cx))),
                    {
                        let slug = slug.clone();
                        move || format!("cancel-{slug}")
                    },
                );
                let apply = named(
                    widgets::button(("apply", ix), "Apply", Kind::Secondary, theme)
                        .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| this.hooks(agent, event.click_count(), cx))),
                    move || format!("apply-{slug}"),
                );
                one(div().flex().items_center().gap(px(6.0)).child(cancel).child(apply).into_any_element())
            }
            Next::Hooks => one(
                named(
                    widgets::button(("set-up", ix), "Set up", Kind::Secondary, theme)
                        .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| this.hooks(agent, event.click_count(), cx))),
                    move || format!("set-up-{slug}"),
                )
                .into_any_element(),
            ),
        }
    }

    /// One agent: what it is, how it stands in a word, what is known of its hooks, and the button.
    fn agent_row(&self, ix: usize, row: &Row, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let agent = row.agent;
        let phase = row.phase();
        let (state_color, dim) = match phase {
            Phase::Ready => (theme.ok, false),
            Phase::Found => (theme.text, false),
            Phase::NeedsSignIn => (theme.warn, false),
            Phase::NotFound => (theme.text_faint, true),
        };
        let detail = row_detail(row).map(|(line, tint)| {
            let color = match tint {
                Tint::Quiet => theme.text_dim,
                Tint::Good => theme.ok,
                Tint::Bad => theme.danger,
            };
            (line, color)
        });
        let version = match &row.probe {
            Probe::Answered { version: Some(version), .. } => {
                Some(version.chars().take(36).collect::<String>())
            }
            _ => None,
        };
        let said = self.said.iter().find(|(said_of, ..)| *said_of == agent);
        let would = self.shown.iter().find(|(shown, _)| *shown == agent);
        let install = self.installing.contains(&agent).then(|| firstrun::install_line(agent)).flatten();
        let button = self.button(ix, row, cx);
        // Under the command that installs it: the click that runs it, in a tab of a terminal where it is all to be seen.
        let run = install.is_some().then(|| {
            let slug = probe::slug(agent.title(), String::new);
            named(
                widgets::button(("install-run", ix), "Open in Terminal", Kind::Secondary, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.install_run(agent, cx))),
                move || format!("welcome-install-run-{slug}"),
            )
        });
        // Which program it is, by its logo.
        let face = match crate::mark::auto_logo(agent.title()) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(crate::rail::monogram(agent.title())),
        };
        div()
            .flex_none()
            .min_h(px(crate::scale::row_height(crate::scale::Row::Listed)))
            .py(px(7.0))
            .flex()
            .items_start()
            .gap(px(12.0))
            .child(
                div()
                    .pt(px(1.0))
                    .child(widgets::disc(28.0, crate::mark::auto_rgb(agent.title()), face, None, theme)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                                    .text_color(if dim { theme.text_faint } else { theme.text })
                                    .child(agent.title()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                                    .text_color(state_color)
                                    .child(phase.word()),
                            )
                            .when_some(version, |line, version| {
                                line.child(
                                    div().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(version)),
                                )
                            }),
                    )
                    .when_some(detail, |column, (detail, color)| {
                        column.child(div().text_size(px(12.0)).text_color(color).child(SharedString::from(detail)))
                    })
                    .when_some(install, |column, line| {
                        column
                            .child(
                                div()
                                    .mt(px(4.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(command_box(&theme, line))
                                    .children(run),
                            )
                            .child(
                                div().pt(px(2.0)).text_size(px(11.0)).text_color(theme.text_dim).child(
                                    "Copied: paste it in a terminal, or use Open in Terminal. Then open this again.",
                                ),
                            )
                    })
                    .when_some(would, |column, (_, lines)| {
                        column
                            .children(lines.iter().map(|line| {
                                div()
                                    .pt(px(2.0))
                                    .text_size(px(11.0))
                                    .text_color(theme.text_dim)
                                    .child(SharedString::from(line.clone()))
                            }))
                            .child(
                                div()
                                    .pt(px(2.0))
                                    .text_size(px(11.0))
                                    .text_color(theme.text)
                                    .child("Nothing was written. Apply does this, and keeps the file as it was beside it."),
                            )
                    })
                    .when_some(said, |column, (_, lines, bad)| {
                        column.children(lines.iter().map(|line| {
                            div()
                                .pt(px(2.0))
                                .text_size(px(11.0))
                                .text_color(if *bad { theme.danger } else { theme.text_dim })
                                .child(SharedString::from(line.clone()))
                        }))
                    }),
            )
            .when_some(button, |row, button| row.child(button))
    }

    /// A key that works from anywhere, and what it does: the key is a button (a click, and the next keys pressed are the shortcut)
    /// with a cross beside it to turn it off, and there is one more button, if there is something to be tried or asked.
    fn key_row(
        &self,
        key: Key,
        detail: impl Into<SharedString>,
        detail_color: Hsla,
        button: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = self.theme;
        let Key { which, name, ix, title, on, spec } = key;
        let recording = self.recording == Some(which);
        // While its keys are recorded the words under the title say what to press, or why what was pressed cannot be it.
        let (detail, detail_color): (SharedString, Hsla) = match (recording, &self.refused) {
            (true, Some(why)) => (why.clone().into(), theme.danger),
            (true, None) => ("Press the keys you want. Esc leaves it as it is, Backspace turns it off".into(), theme.text),
            (false, _) => (detail.into(), detail_color),
        };
        let shown = if recording {
            "Press the keys\u{2026}".to_string()
        } else if on {
            describe_key(true, spec)
        } else {
            "Off".to_string()
        };
        let badge = named(
            controls::key_well(("welcome-key", ix), &theme, recording, on, hotkey::parse(spec).is_ok(), shown)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.record(which, window, cx))),
            move || format!("welcome-key-{name}"),
        );
        let off = (on && !recording).then(|| {
            named(
                controls::icon_button(("welcome-key-off", ix), assets::CLOSE, theme).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| this.pick(vec![Pick::Shortcut(which, None)], cx),
                )),
                move || format!("welcome-key-off-{name}"),
            )
        });
        div()
            .flex_none()
            .min_h(px(44.0))
            .py(px(controls::SM))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(title),
                    )
                    .child(div().text_size(px(12.0)).text_color(detail_color).child(detail))
                    // Under the words, so that they keep the width they need: the key and its cross are at the far end.
                    .when_some(button, |column, button| column.child(div().pt(px(6.0)).flex().child(button))),
            )
            .child(div().flex_none().flex().items_center().gap(px(6.0)).child(badge).children(off))
    }

    /// The button that tries dictation: held, it is the dictation key held (and let go of, the key let go of), so what it does is
    /// what the key does, and the words said come back here.
    fn voice_test_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        // Held down it is listening: the pressed fill stays under the words of the accent for as long as it is.
        let fills = design::quiet(&theme);
        let testing = self.testing;
        named(
            div()
                .id("welcome-voice-test")
                .flex_none()
                .h(px(controls::CONTROL))
                .px(px(controls::LG))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(controls::RADIUS_CARD))
                .cursor_pointer()
                .bg(if testing { fills.pressed } else { fills.fill })
                .text_size(px(12.5))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(fills.ink)
                .when(!testing, |button| button.hover(move |style| style.bg(fills.hover)))
                .child(if self.testing { "Listening\u{2026}" } else { TRY_IT })
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, cx| this.test_voice(true, cx)))
                .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, cx| this.test_voice(false, cx)))
                .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, cx| this.test_voice(false, cx))),
            || "welcome-voice-test".to_string(),
        )
        .into_any_element()
    }

    // ---- the steps -----------------------------------------------------------

    /// The banner above the agents: one button for every agent that is here and has hooks to set up, what it shows before it goes
    /// on, and how it ended. None where there is nothing to say.
    fn everyone_banner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let theme = self.theme;
        let result = self.finished.map(|(set_up, trouble)| (finished_words(set_up, trouble), trouble > 0));
        let (title, detail, agreeing) = match self.everyone() {
            Everyone::Nothing => {
                let (words, trouble) = result.clone()?;
                let detail = if trouble {
                    "What went wrong is under the agent. Take out puts back what was set up."
                } else {
                    "A backup of each file as it was is beside it, and Take out puts things back."
                };
                (words, detail.to_string(), None)
            }
            Everyone::Offer(agents) => {
                let names: Vec<&str> = agents.iter().map(|agent| agent.title()).collect();
                (
                    "Set up every agent found here".to_string(),
                    format!(
                        "{}: lets Cursio see when each works, waits or is done. Nothing is written until you Apply.",
                        names.join(", ")
                    ),
                    Some(false),
                )
            }
            Everyone::Agree(count) => (
                "Nothing is written yet".to_string(),
                format!(
                    "{} would be set up: what changes is under each one. Apply writes them and keeps the old files.",
                    agents_count(count)
                ),
                Some(true),
            ),
        };
        // What the last press ended in stays under an offer that is made again (an agent that had trouble is still to be set up).
        let before = result.filter(|_| agreeing == Some(false)).map(|(words, _)| words);
        let buttons = agreeing.map(|agree| {
            let apply = named(
                widgets::button("welcome-setup-all", if agree { "Apply to all" } else { "Set up all" }, Kind::Primary, theme)
                    .on_click(cx.listener(|this, event: &ClickEvent, _, cx| this.set_up_all(event.click_count(), cx))),
                || "welcome-setup-all".to_string(),
            );
            let cancel = agree.then(|| {
                named(
                    widgets::button("welcome-setup-all-cancel", "Cancel", Kind::Quiet, theme)
                        .on_click(cx.listener(|this, event: &ClickEvent, _, cx| this.cancel_all(event.click_count(), cx))),
                    || "welcome-setup-all-cancel".to_string(),
                )
            });
            div().flex_none().flex().items_center().gap(px(6.0)).children(cancel).child(apply)
        });
        // The title and the buttons share a line, and the words under them have the whole width of the banner: beside the buttons they were
        // left with a column of a third of it, and the banner was as tall as three agents, which pushed the rows (and the Install of the
        // last of them, out of the reach of a short scroll) down the card.
        Some(
            div()
                .flex_none()
                .mt(px(controls::SM))
                .px(px(controls::MD))
                .py(px(controls::MD))
                .rounded(px(controls::RADIUS_CARD))
                .tone(&theme, Tone::Sunken)
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13.5))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(theme.text)
                                .child(SharedString::from(title)),
                        )
                        .when_some(buttons, |line, buttons| line.child(buttons)),
                )
                .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(detail)))
                .when_some(before, |banner, words| {
                    banner.child(div().text_size(px(12.0)).text_color(theme.warn).child(SharedString::from(words)))
                }),
        )
    }

    /// What Yes writes, in a line, for the agents that are here and read skills.
    fn teach_line(&self) -> String {
        let names: Vec<&str> = self.rows.iter().filter(|row| row.here && row.agent.library_agent().is_some()).map(|row| row.agent.title()).collect();
        firstrun::teach_writes(&names)
    }

    /// The offer to teach the agents on this Mac about Cursio, asked once and not where no agent is found: a section of its own
    /// under the name that Settings has for it, a line on what it writes, and the two answers. Once taught, it says so, and where
    /// it is taken away.
    fn teach_section(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !firstrun::teach_is_asked(&self.rows, self.teach_dismissed) {
            return None;
        }
        let theme = self.theme;
        let title = div()
            .flex_1()
            .min_w_0()
            .text_size(px(13.0))
            .line_height(px(18.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(theme.text)
            .child(crate::settings_ui::teach_page::TEACH);
        let section = div().flex_none().pt(px(controls::LG)).flex().flex_col().gap(px(2.0));
        if self.teach_done || self.config.tell_agents {
            return Some(
                section
                    .child(div().flex().child(title))
                    .child(div().py(px(4.0)).text_size(px(12.0)).text_color(theme.ok).child(TAUGHT)),
            );
        }
        let not_now = named(
            widgets::button("welcome-teach-not-now", "Not now", Kind::Quiet, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.teach_not_now(cx))),
            || "welcome-teach-not-now".to_string(),
        );
        let yes = named(
            widgets::button("welcome-teach-yes", "Yes", Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.teach_yes(cx))),
            || "welcome-teach-yes".to_string(),
        );
        Some(
            section
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(title)
                        .child(div().flex_none().flex().items_center().gap(px(6.0)).child(not_now).child(yes)),
                )
                .child(self.note(self.teach_line())),
        )
    }

    /// Step 1: every agent, the ones that are here first.
    fn agents_body(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let rows = self.rows.clone();
        let mut agent_rows = Vec::new();
        for (ix, row) in rows.iter().enumerate() {
            agent_rows.push(self.agent_row(ix, row, cx));
        }
        // Where no agent is found nothing can be set up and nobody is to be taught: the list says so once, and what is asked of the
        // agents that are here (a banner, a question, a note on what the buttons write) is not asked.
        let none_found = firstrun::none_found(&rows, self.asking);
        let banner = self.everyone_banner(cx);
        let teach = self.teach_section(cx);
        // The rows keep a distance from the banner when no question stands between them (the question has its own room above it).
        let apart = banner.is_some() && teach.is_none();
        self.body()
            .children(banner)
            .when(apart, |body| body.child(div().flex_none().h(px(controls::MD))))
            .children(teach)
            .when(none_found, |body| body.child(self.note(firstrun::NONE_FOUND_LIST)))
            .children(agent_rows)
    }

    /// Step 3: a folder, and an agent to start in it. With no agent found there is no choice of one to make: the step says so in a
    /// line, and its one action shows how to get one.
    fn first_tab_body(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let folders = self.folders.iter().enumerate().map(|(ix, folder)| {
            named(
                widgets::chip(
                    ("folder", ix),
                    format!("{}   {}", folder.label, tail(&crate::install::shown(&folder.path), 40)),
                    ix == self.folder,
                    theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.folder = ix;
                    cx.notify();
                })),
                move || format!("folder-{ix}"),
            )
        });
        let body = self
            .body()
            .child(self.section("Folder"))
            .child(div().flex().flex_col().items_start().gap(px(6.0)).py(px(4.0)).children(folders));
        if firstrun::none_found(&self.rows, self.asking) {
            let action = named(
                widgets::button("first-tab-install", firstrun::SHOW_HOW_TO_INSTALL, Kind::Secondary, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_install_lines(cx))),
                || "first-tab-install".to_string(),
            );
            return body
                .child(self.section("Agent"))
                .child(self.note(firstrun::start_sentence(true, None)))
                .child(div().flex_none().pt(px(4.0)).flex().child(action))
                .when(self.first_tab_install, |body| body.child(self.install_lines()));
        }
        let mut choices: Vec<(Option<Agent>, &'static str)> =
            self.rows.iter().filter(|row| row.here).map(|row| (Some(row.agent), row.agent.title())).collect();
        choices.push((None, "Just a shell"));
        let agents = choices.into_iter().enumerate().map(|(ix, (agent, title))| {
            named(
                widgets::chip(("first-agent", ix), title, self.agent == agent, theme).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.agent = agent;
                        this.agent_chosen = true;
                        cx.notify();
                    },
                )),
                move || match agent {
                    Some(agent) => format!("first-agent-{}", probe::slug(agent.title(), String::new)),
                    None => "first-agent-shell".to_string(),
                },
            )
        });
        let signed_out = self
            .agent
            .and_then(|agent| self.rows.iter().find(|row| row.agent == agent))
            .is_some_and(|row| row.phase() == Phase::NeedsSignIn);
        body.child(self.section("Agent"))
            .child(div().flex().flex_wrap().items_start().gap(px(6.0)).py(px(4.0)).children(agents))
            .when(signed_out, |body| {
                body.child(self.note("It says it is signed out: go back to sign in first, or sign in inside it."))
            })
            .child(self.note(self.start_says()))
    }

    /// What Start opens, in one line (`firstrun::start_sentence`), for the agent that is chosen now.
    fn start_says(&self) -> String {
        let chosen = self.agent.map(|agent| agent.title());
        firstrun::start_sentence(firstrun::none_found(&self.rows, self.asking), chosen)
    }

    /// How each agent is installed, one line each, under the action that shows them. They are only shown: the person runs one.
    fn install_lines(&self) -> Div {
        let theme = self.theme;
        div().flex_none().flex().flex_col().gap(px(6.0)).pt(px(10.0)).children(firstrun::install_lines().into_iter().map(|(agent, line)| {
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(div().flex_none().w(px(104.0)).text_size(px(12.0)).text_color(theme.text_dim).child(agent.title()))
                .child(command_box(&theme, line))
        }))
    }

    /// The terminals that left settings, each with the click that reads it. Nothing is read before.
    fn look_rows(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let theme = self.theme;
        self.looks.iter().enumerate().map(|(ix, found)| {
            let source = found.source;
            div()
                .flex_none()
                .min_h(px(crate::scale::row_height(crate::scale::Row::Listed)))
                .py(px(7.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(theme.text)
                                .child(source.title()),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(theme.text_dim)
                                .child(SharedString::from(tail(&crate::install::shown(&found.path), 52))),
                        ),
                )
                .child(named(
                    widgets::button(("look-at", ix), "Look at it\u{2026}", Kind::Secondary, theme)
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(WelcomeEvent::Import(source)))),
                    move || format!("welcome-look-{}", source.word()),
                ))
        }).collect()
    }

    /// A card that is a choice: a picture over its name, the accent round the picture when it is the one in use. What a click does
    /// is for the caller to add.
    fn card_of(&self, id: impl Into<gpui_kit::ElementId>, label: &'static str, chosen: bool, picture: Div) -> Stateful<Div> {
        controls::picture_choice(id, label, chosen, picture, &self.theme)
    }

    /// The colour schemes as small windows in their own colours, and the one that follows the system. A click dresses the window in
    /// it at once.
    fn theme_choice(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let swatches = PRESETS.iter().enumerate().filter_map(|(ix, id)| {
            let id: &'static str = id;
            let scheme = schemes::find(id)?;
            let choice = ThemeChoice::from_word(id);
            let card = self
                .card_of(("welcome-theme", ix), scheme.name, self.config.theme == choice, scheme_picture(&Theme::from_scheme(scheme)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.choose_theme(choice, cx)));
            Some(named(card, move || format!("welcome-theme-{id}")))
        });
        // The choice that follows the system is a card like the others, a window of half of each of the two looks, and the first of them.
        let (dark, light) = (Theme::from_scheme(schemes::default_for(Appearance::Dark)), Theme::from_scheme(schemes::default_for(Appearance::Light)));
        let follow = named(
            self.card_of(("welcome-theme", 99usize), "Follow the system", self.config.theme == ThemeChoice::Auto, halves_picture(&dark, &light))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.choose_theme(ThemeChoice::Auto, cx))),
            || "welcome-theme-auto".to_string(),
        );
        div()
            .flex_none()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(controls::SM))
            .py(px(controls::XS))
            .child(controls::picture_track(&theme).flex_wrap().w_full().child(follow).children(swatches))
    }

    /// Where the tabs are, as two small windows of the look that is in use: along the top, or down the side.
    fn tabs_choice(&self, cx: &mut Context<Self>) -> Div {
        let cards = [
            ("welcome-tabs-horizontal", "Horizontal", TabsLayout::Horizontal),
            ("welcome-tabs-vertical", "Vertical", TabsLayout::Vertical),
        ]
        .map(|(name, label, layout)| {
            named(
                self.card_of(name, label, self.config.tabs == layout, presets::tabs_picture(layout, &self.theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.choose_tabs(layout, cx))),
                move || name.to_string(),
            )
        });
        controls::picture_track(&self.theme).self_start().children(cards)
    }

    /// One of two ways for agents to start, as a card: what the scripts call it, its name and what it is, and a border in the accent
    /// when it is the one in use. A click, when it is `enabled`, makes every agent that can be told start that way.
    fn way_card(
        &self,
        (name, title, detail): (&'static str, &'static str, &'static str),
        chosen: bool,
        enabled: bool,
        chat: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = self.theme;
        named(
            div()
                .id(name)
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .px(px(controls::MD))
                .py(px(controls::MD))
                .rounded(px(controls::RADIUS_CARD))
                // The one in use is raised out of the track; one that cannot be picked has no pointer and its words are faint.
                .when(chosen, |card| card.tone(&theme, Tone::Raised))
                .when(enabled, |card| card.cursor_pointer())
                .when(enabled && !chosen, |card| card.hover_tone(&theme, Tone::Sunken).pressed_tone(&theme, Tone::Sunken))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.choose_experience(chat, cx)))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(if enabled { theme.text } else { theme.text_faint })
                        .child(title),
                )
                .child(div().text_size(px(12.0)).text_color(if enabled { theme.text_dim } else { theme.text_faint }).child(detail)),
            move || name.to_string(),
        )
    }

    /// How agents start: as a chat that Cursio draws, or in their own screen. It is for the agents on this Mac that have both.
    fn experience_choice(&self, cx: &mut Context<Self>) -> Div {
        let capable = self.capable();
        let now = firstrun::experience(&self.config, &capable);
        let enabled = now.is_some();
        let said = match now {
            None => "No agent on this Mac can run as a thread yet. Settings, Agents lists them when one can.".to_string(),
            Some(Experience::Mixed) => format!(
                "Some of them open as threads and some do not: pick one to make them all so ({}).",
                capable.iter().map(|agent| agent.title()).collect::<Vec<_>>().join(", ")
            ),
            Some(_) => format!(
                "For {}. An agent that comes later starts in Terminal until Settings, Agents says otherwise.",
                capable.iter().map(|agent| agent.title()).collect::<Vec<_>>().join(", ")
            ),
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .py(px(4.0))
            .child(
                div()
                    .flex()
                    .gap(px(controls::XS))
                    .p(px(controls::XS))
                    .rounded(px(controls::RADIUS_BIG))
                    .tone(&self.theme, Tone::Sunken)
                    .child(self.way_card(
                        (
                            "welcome-mode-chat",
                            "Thread",
                            "A thread that Cursio draws. It can give the agent its tools.",
                        ),
                        now == Some(Experience::Chat),
                        enabled,
                        true,
                        cx,
                    ))
                    .child(self.way_card(
                        (
                            "welcome-mode-tui",
                            "Terminal",
                            "The agent runs as a program, as in any terminal",
                        ),
                        now == Some(Experience::Terminal),
                        enabled,
                        false,
                        cx,
                    )),
            )
            .child(self.note(said))
    }

    /// The cockpit tools: one switch for what threads are given of Cursio's tools and for a checkpoint at each turn.
    fn cockpit_card(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let on = self.config.chat_tools() != ChatTools::None;
        let (tools, checkpoints) = cockpit_words(&self.config);
        let id: gpui_kit::ElementId = "welcome-cockpit-tools".into();
        let switch = named(
            // A flex box, so that the mark of its name (which is out of the flow) is at its start, and not after the switch.
            div().id(id.clone()).flex().flex_none().child(
                Switch::new((id, "switch"))
                    .checked(on)
                    .on_click(cx.listener(|this, flipped: &bool, _, cx| this.cockpit(*flipped, cx))),
            ),
            || "welcome-cockpit-tools".to_string(),
        );
        div()
            .flex_none()
            .mt(px(controls::XS))
            .py(px(controls::SM))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child("Give threads Cursio\u{2019}s tools, and keep a checkpoint at each turn"),
                    )
                    .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(tools))
                    .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(checkpoints)),
            )
            .child(switch)
    }

    /// What went wrong when a choice was written, at the top of the step it was made in.
    fn trouble_note(&self) -> Option<Div> {
        let problem = self.trouble.clone()?;
        Some(div().flex_none().pt(px(10.0)).text_size(px(12.0)).text_color(self.theme.danger).child(SharedString::from(problem)))
    }

    /// The step about the look and the way of working: a colour scheme, where the tabs are, how agents start, what chats are given;
    /// and, where another terminal left settings, the way to bring them along. Every choice is a setting that is written when it is
    /// clicked.
    fn look_body(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let rows = self.look_rows(cx);
        let others = !rows.is_empty();
        self.body()
            .children(self.trouble_note())
            // What Thread and Terminal mean is the choice that matters here, so it is in sight at the top.
            .child(self.section("How agents start"))
            .child(self.experience_choice(cx))
            .child(self.section("Color scheme"))
            .child(self.theme_choice(cx))
            .child(self.section("Tabs"))
            .child(self.tabs_choice(cx))
            .child(self.section("Cockpit tools"))
            .child(self.cockpit_card(cx))
            .when(others, |body| {
                body.child(self.section("Bring your look along"))
                    .child(self.note(
                        "These files exist, and Cursio has not opened them. Look at it reads one and shows what would come along; nothing changes until you press Import.",
                    ))
                    .children(rows)
                    .child(self.note("The config is copied before anything is written, and Settings, Appearance, Import has Undo import."))
            })
    }

    /// Step 4: the keys that work from anywhere, and dictation. Each key is a button to change it by, and dictation and the screen
    /// can be tried from here.
    fn hints_body(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let config = self.config.clone();
        // Dictation says what macOS says of the microphone, and asks for it when a click says so: nothing is asked before.
        let asking = config.voice.enabled && self.access == Access::Undecided;
        let (dictation_detail, dictation_color) = match (&self.access, config.voice.enabled) {
            (Access::Refused(why), true) => (why.clone(), theme.danger),
            _ => ("Hold it and say it: the words are typed where the cursor is".to_string(), theme.text_dim),
        };
        let allow = asking.then(|| {
            named(
                widgets::button("welcome-allow", "Allow\u{2026}", Kind::Secondary, theme)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WelcomeEvent::AllowVoice))),
                || "welcome-allow".to_string(),
            )
            .into_any_element()
        });
        // It can be tried once macOS lets it listen: before that Allow is the button, and a try would only ask.
        let test = (config.voice.enabled && self.access == Access::Ready).then(|| self.voice_test_button(cx));
        let dictation_buttons = (allow.is_some() || test.is_some())
            .then(|| div().flex_none().flex().items_center().gap(px(6.0)).children(allow).children(test).into_any_element());
        let dictation = self.key_row(
            Key { which: Shortcut::Dictation, name: "voice", ix: 2, title: "Dictation", on: config.voice.enabled, spec: &config.voice.key },
            dictation_detail,
            dictation_color,
            dictation_buttons,
            cx,
        );
        let voice_note = asking.then_some("Allow asks macOS for the microphone and speech recognition now.");
        let heard = self.heard.clone().map(|words| {
            div()
                .flex_none()
                .py(px(4.0))
                .text_size(px(12.0))
                .text_color(theme.text)
                .child(SharedString::from(format!("You said: \u{201c}{words}\u{201d}. That is what is typed where the cursor is.")))
        });
        let region = named(
            widgets::button("welcome-region-try", TRY_IT, Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.try_region(cx))),
            || "welcome-region-try".to_string(),
        )
        .into_any_element();
        self.body()
            .children(self.trouble_note())
            .child(self.note("Click a key, then press the keys you want. The cross turns it off."))
            .child(self.key_row(
                Key { which: Shortcut::Window, name: "window", ix: 0, title: "Show Cursio", on: config.hotkey.enabled, spec: &config.hotkey.key },
                "Works from any app. Press it again to hide Cursio",
                theme.text_dim,
                None,
                cx,
            ))
            .child(self.key_row(
                Key {
                    which: Shortcut::Agents,
                    name: "rail",
                    ix: 1,
                    title: "Answer agents",
                    on: !config.rail.key.trim().is_empty(),
                    spec: &config.rail.key,
                },
                "Opens the agent that waits most",
                theme.text_dim,
                None,
                cx,
            ))
            .child(dictation)
            .when_some(voice_note, |body, note| body.child(self.note(note)))
            .children(heard)
            .child(self.key_row(
                Key { which: Shortcut::Region, name: "region", ix: 3, title: "Point at the screen", on: config.region.enabled, spec: &config.region.key },
                "Draw a frame; the picture goes to the agent",
                theme.text_dim,
                Some(region),
                cx,
            ))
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
        let height = (f32::from(viewport.height) * 0.9).min(720.0);
        let step = self.step;
        let body = match step {
            Step::Agents => self.agents_body(cx),
            Step::FirstTab => self.first_tab_body(cx),
            Step::Hints => self.hints_body(cx),
            Step::Look => self.look_body(cx),
        };
        let (primary_label, primary_name) = match step {
            Step::Agents | Step::Look => ("Next", "welcome-next"),
            Step::FirstTab => ("Start", "welcome-start"),
            Step::Hints => ("Done", "welcome-done"),
        };
        // More above or below what the body shows is said by a fade at that edge, painted when the body is.
        let fades = edge_fades(self.scroll.clone(), design::fill(&theme, Tone::Floating), self.edges_seen.clone());
        let (number, count) = (self.number(step), self.steps().len());
        let (before, after) = (self.before(step), self.after(step));
        let others = !self.looks.is_empty();
        // The one thing to do is the accent: while there are agents to set up, that is the button of the banner and the way on is quiet.
        let primary_kind = if step == Step::Agents && !matches!(self.everyone(), Everyone::Nothing) { Kind::Secondary } else { Kind::Primary };

        div()
            .id("welcome")
            .key_context("Welcome")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(px((f32::from(viewport.height) * 0.05).max(24.0)))
            .bg(theme.scrim)
            .track_focus(&self.focus)
            // While a shortcut is recorded every key is for it, and no action of the app takes the key before it is seen.
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if let Some(which) = this.recording {
                    this.record_key(which, event, cx);
                    cx.stop_propagation();
                }
            }))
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
            .child(
                widgets::card(theme)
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
                            .pt(px(22.0))
                            .pb(px(12.0))
                            .flex()
                            .items_start()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(theme.text_faint)
                                            .child(SharedString::from(if number == 1 {
                                                format!("Welcome to Cursio \u{b7} step {number} of {count}")
                                            } else {
                                                format!("Step {number} of {count}")
                                            })),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(21.0))
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(step.title(others)),
                                    )
                                    .child(div().text_size(px(12.5)).text_color(theme.text_dim).child(step.line())),
                            )
                            .child(named(
                                controls::icon_button("welcome-close", assets::CLOSE, theme)
                                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WelcomeEvent::Done))),
                                || "welcome-close".to_string(),
                            )),
                    )
                    .child(widgets::scrolling(body, &self.scroll).child(fades))
                    .child(
                        div()
                            .h(px(56.0))
                            .flex_none()
                            .px(px(controls::XL))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(11.5))
                                    .text_color(theme.text_dim)
                                    .child(CHANGE_IN_SETTINGS),
                            )
                            .when(step == Step::Hints, |footer| {
                                footer.child(named(
                                    widgets::button("welcome-settings", "Settings", Kind::Quiet, theme)
                                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WelcomeEvent::Settings))),
                                    || "welcome-settings".to_string(),
                                ))
                            })
                            .when_some(before, |footer, before| {
                                footer.child(named(
                                    widgets::button("welcome-back", "Back", Kind::Quiet, theme)
                                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.go(before, cx))),
                                    || "welcome-back".to_string(),
                                ))
                            })
                            .when_some(after, |footer, after| {
                                footer.child(named(
                                    widgets::button("welcome-skip", "Skip", Kind::Quiet, theme)
                                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.go(after, cx))),
                                    || "welcome-skip".to_string(),
                                ))
                            })
                            .child(named(
                                widgets::button(primary_name, primary_label, primary_kind, theme)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.primary(cx))),
                                move || primary_name.to_string(),
                            )),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row_of(agent: Agent, here: bool, hooks: Standing, signed_in: Option<bool>) -> Row {
        let program = here.then(|| PathBuf::from("/stand-in"));
        Row { agent, here, program, probe: Probe::Answered { version: None, signed_in }, hooks, place: "~/.stand-in/settings.json".into() }
    }

    #[test]
    fn the_line_under_an_agent_says_what_its_button_writes_how_it_stands_or_nothing_where_it_was_not_found() {
        let here = |hooks| row_of(Agent::Claude, true, hooks, Some(true));
        let quiet = |line: &str| Some((line.to_string(), Tint::Quiet));
        // (the row, its line)
        assert_eq!(row_detail(&row_of(Agent::Claude, false, Standing::Open, None)), None, "not found says that once, beside the name");
        assert_eq!(row_detail(&row_of(Agent::Grok, false, Standing::Absent, None)), None);
        assert_eq!(row_detail(&here(Standing::Open)), quiet("Writes to ~/.stand-in/settings.json and keeps the old file"));
        assert_eq!(
            row_detail(&here(Standing::Done)),
            Some(("Set up in ~/.stand-in/settings.json. Take out puts it back".to_string(), Tint::Good))
        );
        assert_eq!(row_detail(&here(Standing::Some(2, 7))), quiet("Partly set up (2 of 7). Set up adds the rest"));
        assert_eq!(row_detail(&here(Standing::Untrusted)), quiet("Set up, but Codex does not trust it yet. Set up tells it to"));
        assert_eq!(row_detail(&here(Standing::Old)), quiet("An older Cursio's extension is there. Set up replaces it"));
        assert_eq!(row_detail(&here(Standing::Trouble("not json".into()))), Some(("not json".to_string(), Tint::Bad)));
        assert_eq!(row_detail(&row_of(Agent::Omp, true, Standing::Itself, None)), quiet(Agent::Omp.gives()));
        assert!(row_detail(&row_of(Agent::Codex, true, Standing::Open, Some(false))).is_some_and(|(line, _)| line.starts_with("Signed out.")));
        // Where the file is not known the line says so in words, and never leaves a gap.
        let mut nowhere = here(Standing::Open);
        nowhere.place.clear();
        assert_eq!(row_detail(&nowhere), quiet("Writes to its own settings and keeps the old file"));
    }

    #[test]
    fn no_line_under_an_agent_says_the_old_name_of_a_button_or_the_old_note_that_is_now_said_where_the_button_is() {
        for hooks in [Standing::Open, Standing::Done, Standing::Some(1, 3), Standing::Untrusted, Standing::Old, Standing::Itself, Standing::Absent] {
            for agent in Agent::ALL {
                let (line, _) = row_detail(&row_of(agent, true, hooks.clone(), Some(true))).expect("a line");
                assert!(!line.contains("Set up status") && !line.contains("Status is set up"), "{agent:?} {hooks:?}: {line}");
            }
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

    #[test]
    fn the_welcome_asks_the_teaching_question_under_the_name_that_settings_has_for_it() {
        // One name, from one place: the block in Settings and the question here are called by the same string, and it is this.
        assert_eq!(crate::settings_ui::teach_page::TEACH, "Teach my agents about Cursio");
    }

    #[test]
    fn what_is_shown_takes_no_click_for_a_moment_and_never_the_second_click_of_a_double_click() {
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
    fn what_the_one_button_did_is_told_in_how_many_agents_were_set_up_and_how_many_had_trouble() {
        let table = [
            ((3, 0), "3 agents set up"),
            ((1, 0), "1 agent set up"),
            ((2, 1), "2 agents set up, 1 agent had trouble"),
            ((0, 2), "2 agents had trouble"),
            ((0, 1), "1 agent had trouble"),
            ((0, 0), "Nothing was set up"),
        ];
        for ((set_up, trouble), words) in table {
            assert_eq!(finished_words(set_up, trouble), words, "{set_up} and {trouble}");
        }
    }

    #[test]
    fn every_swatch_is_a_scheme_and_a_click_on_it_writes_that_scheme() {
        for id in PRESETS {
            let scheme = schemes::find(id).unwrap_or_else(|| panic!("{id} is not one of the schemes"));
            let choice = ThemeChoice::from_word(id);
            assert_eq!(choice.word(), *id, "the pick writes the id the swatch has");
            assert_ne!(choice, ThemeChoice::Auto, "{id}");
            assert_eq!(theme_name(choice), scheme.name);
        }
        // Cursio's own two come first, and the last row of swatches is full: four to a row.
        assert_eq!(PRESETS[..2], ["dark", "light"]);
        assert_eq!(PRESETS.len() % 4, 0);
        assert_eq!(theme_name(ThemeChoice::Auto), "follows the system");
        assert_eq!(theme_name(ThemeChoice::Dark), "Cursio Dark");
        // A look that came from another terminal is not a scheme: its id is its name.
        assert_eq!(theme_name(ThemeChoice::Scheme("imported-ghostty")), "imported-ghostty");
    }

    #[test]
    fn the_switch_for_the_cockpit_tools_writes_the_level_the_tools_page_chose_and_the_checkpoints_and_only_what_is_not_so_yet() {
        use crate::config::ToolsSet;
        let mut config = Config::default();
        // As it comes: the threads are given the Tools page's level (`panes`), and keep checkpoints without being told to;
        // turning the switch off writes `chat_tools = "none"`, and turning it back on writes both.
        assert_eq!(cockpit_picks(&config, false), [Pick::ChatTools(ChatTools::None)]);
        assert_eq!(cockpit_picks(&config, true), [Pick::Checkpoints(true)]);
        config.chat_tools = Some(ChatTools::None);
        assert_eq!(cockpit_picks(&config, true), [Pick::ChatTools(ChatTools::Panes), Pick::Checkpoints(true)]);
        assert!(cockpit_picks(&config, false).is_empty());
        // The level is the one the Tools page has chosen for the agents that are given the tools: that page's switch for chats.
        config.tools.set = ToolsSet::Screen;
        assert_eq!(cockpit_picks(&config, true), [Pick::ChatTools(ChatTools::All), Pick::Checkpoints(true)]);
        config.tools.set = ToolsSet::Look;
        assert_eq!(cockpit_picks(&config, true), [Pick::ChatTools(ChatTools::Read), Pick::Checkpoints(true)]);
        // Turned on already: only what is missing is written; turned off, both go.
        config.chat_tools = Some(ChatTools::Read);
        config.checkpoints = Some(true);
        assert!(cockpit_picks(&config, true).is_empty());
        assert_eq!(cockpit_picks(&config, false), [Pick::ChatTools(ChatTools::None), Pick::Checkpoints(false)]);
        config.checkpoints = Some(false);
        assert_eq!(cockpit_picks(&config, true), [Pick::Checkpoints(true)]);
        // What it writes is what the config says when it is read back, and it is one write.
        let off_first = Config { chat_tools: Some(ChatTools::None), ..Config::default() };
        let changes: Vec<crate::config_edit::Change> = cockpit_picks(&off_first, true).iter().flat_map(Pick::changes).collect();
        let text = crate::config_edit::apply(crate::config::TEMPLATE, &changes).unwrap();
        let written = Config::parse(&text).unwrap();
        assert_eq!((written.chat_tools(), written.checkpoints), (ChatTools::Panes, Some(true)), "{text}");
        let changes: Vec<crate::config_edit::Change> = cockpit_picks(&written, false).iter().flat_map(Pick::changes).collect();
        let off = Config::parse(&crate::config_edit::apply(&text, &changes).unwrap()).unwrap();
        assert_eq!((off.chat_tools(), off.checkpoints), (ChatTools::None, Some(false)));
    }

    #[test]
    fn the_cockpit_card_says_what_chats_are_given_at_the_level_that_is_on_or_would_be() {
        use crate::config::ToolsSet;
        let mut config = Config::default();
        let (tools, checkpoints) = cockpit_words(&config);
        assert!(tools.contains("panes") && tools.contains("browser"), "{tools}");
        assert!(checkpoints.starts_with("A checkpoint"), "chats keep them unless the config says no: {checkpoints}");
        config.checkpoints = Some(false);
        assert!(cockpit_words(&config).1.starts_with("Turn it on"));
        // Off, it says what turning it on would give: the level the Tools page has chosen.
        config.tools.set = ToolsSet::Screen;
        assert!(cockpit_words(&config).0.contains("see the screen"));
        // On, it says what is given, which is what the config says (a level that was chosen by hand stays).
        config.chat_tools = Some(ChatTools::Read);
        config.checkpoints = Some(true);
        let (tools, checkpoints) = cockpit_words(&config);
        assert!(tools.contains("look at"), "{tools}");
        assert!(checkpoints.starts_with("A checkpoint"), "{checkpoints}");
    }

    #[test]
    fn the_switch_and_the_welcome_card_agree() {
        use crate::config::ToolsSet;
        let agree = |config: &Config| {
            let settings_on = config.chat_tools() != ChatTools::None;
            let welcome_on = config.chat_tools() != ChatTools::None;
            assert_eq!(settings_on, welcome_on);
            settings_on
        };
        // Fresh config: both stand on, at `panes`, with checkpoints on.
        let fresh = Config::default();
        assert!(agree(&fresh));
        assert_eq!(fresh.chat_tools(), ChatTools::Panes);
        assert!(cockpit_words(&fresh).0.contains("panes") && cockpit_words(&fresh).0.contains("browser"));
        // Turning the welcome switch off writes `Pick::ChatTools(ChatTools::None)` and leaves checkpoints as they were.
        let off_picks = cockpit_picks(&fresh, false);
        assert_eq!(off_picks, [Pick::ChatTools(ChatTools::None)]);
        let off_changes: Vec<crate::config_edit::Change> = off_picks.iter().flat_map(Pick::changes).collect();
        let off_text = crate::config_edit::apply(crate::config::TEMPLATE, &off_changes).unwrap();
        let turned_off = Config::parse(&off_text).unwrap();
        assert!(!agree(&turned_off));
        assert_eq!((turned_off.chat_tools, turned_off.chat_tools(), turned_off.checkpoints), (Some(ChatTools::None), ChatTools::None, None));
        // Turning it on again writes the Tools page's level (and checkpoints).
        let mut with_look = turned_off.clone();
        with_look.tools.set = ToolsSet::Look;
        let on_picks = cockpit_picks(&with_look, true);
        assert_eq!(on_picks, [Pick::ChatTools(ChatTools::Read), Pick::Checkpoints(true)]);
        let on_changes: Vec<crate::config_edit::Change> = on_picks.iter().flat_map(Pick::changes).collect();
        let on_text = crate::config_edit::apply(&off_text, &on_changes).unwrap();
        let turned_on = Config::parse(&on_text).unwrap();
        assert!(agree(&turned_on));
        assert_eq!((turned_on.chat_tools, turned_on.chat_tools()), (Some(ChatTools::Read), ChatTools::Read));
    }

    #[test]
    fn a_key_is_refused_when_another_shortcut_that_is_on_has_it_and_free_when_that_one_is_off() {
        let mut config = Config::default();
        config.hotkey.enabled = true;
        config.hotkey.key = "ctrl-alt-a".into();
        config.voice.enabled = true;
        config.voice.key = "ctrl-alt-b".into();
        config.rail.key = "ctrl-alt-c".into();
        config.region.enabled = true;
        config.region.key = "ctrl-alt-d".into();
        config.next_waiting = "ctrl-alt-e".into();
        let table = [
            (Shortcut::Agents, "ctrl-alt-a", Some("Show Cursio")),
            (Shortcut::Region, "ctrl-alt-b", Some("Dictation")),
            (Shortcut::Window, "ctrl-alt-c", Some("Answering agents")),
            (Shortcut::Window, "ctrl-alt-d", Some("Pointing at the screen")),
            (Shortcut::Window, "ctrl-alt-e", Some("Next agent that waits")),
            // Its own key is free for it, and so is one that nothing has.
            (Shortcut::Window, "ctrl-alt-a", None),
            (Shortcut::Dictation, "ctrl-alt-f", None),
            // Written another way, it is the same key.
            (Shortcut::Agents, "ctrl+alt+A", Some("Show Cursio")),
            // What is not a key is not asked about.
            (Shortcut::Window, "not a key", None),
        ];
        for (which, spec, by) in table {
            assert_eq!(clash(&config, which, spec), by, "{which:?} asked for {spec}");
        }
        // A shortcut that is off holds no key: dictation off, the one for the agents emptied.
        config.voice.enabled = false;
        config.rail.key = String::new();
        assert_eq!(clash(&config, Shortcut::Window, "ctrl-alt-b"), None);
        assert_eq!(clash(&config, Shortcut::Window, "ctrl-alt-c"), None);
        assert_eq!(clash(&config, Shortcut::Window, "ctrl-alt-d"), Some("Pointing at the screen"));
        // Every shortcut has a word of its own in what the welcome says.
        let words: HashSet<&str> =
            [Shortcut::Window, Shortcut::Dictation, Shortcut::Agents, Shortcut::Region, Shortcut::NextWaiting, Shortcut::QuickEntry]
                .map(shortcut_word)
                .into();
        assert_eq!(words.len(), 6);
        // The bar's own key is one that two shortcuts cannot share.
        config.quick_entry.key = "ctrl-alt-g".into();
        assert_eq!(clash(&config, Shortcut::Window, "ctrl-alt-g"), Some("Quick Entry"));
        assert_eq!(clash(&config, Shortcut::QuickEntry, "ctrl-alt-g"), None);
    }

    #[test]
    fn asking_again_starts_the_pause_again() {
        let at = Instant::now();
        let mut settling = Settling::default();
        settling.begin(at);
        let later = at + Duration::from_secs(10);
        assert!(settling.takes(later, 1));
        settling.begin(later);
        assert!(!settling.takes(later + Duration::from_millis(100), 1));
        assert!(settling.takes(later + Settling::FOR, 1));
    }
}
