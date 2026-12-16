//! The rail on the screen: a pill of glass at the edge with a tile for each
//! agent, and a card that opens beside it for the one that was picked.
//!
//! What the windows show is `RailState`; what the user does in them comes
//! back as `RailEvent`s, which the shell answers (it is the one that knows
//! the panes). `Host` is the shell's part: it keeps the state, and opens,
//! moves and closes the two windows as the agents come and go.

use crate::agent_row;
use crate::assets;
use crate::config::RailPeeks;
use crate::design::card as anatomy;
use crate::design::springs;
use crate::design::{self, Lit, Surface as _, Tone};
use crate::field::{Field, FieldEvent};
use crate::panel::{self, Look as PanelLook, Native, Shape};
use crate::rail::draft::{Reply, Target, Turn};
use crate::rail::hand_over::{self, Phase};
use crate::rail::{
    self, ACTIVITY, Agent, Block, CARD_WIDTH, Card, DOT, DOT_GAP, Dismissal, FOOT_GAP, FOOTER,
    HEADER, INSET, Key, LINE, Look, OPTION, OPTION_GAP, PAD, PILL_PAD, PILL_WIDTH, REPLY, SECTION, Show,
    Side, Silence, TAIL_LINE, TAIL_PAD, TILE, Tally, Tool,
};
use crate::shell::Shell;
use crate::summon::Frame;
use crate::theme::Theme;
use crate::widgets::{self, Face};
use crate::workspace::{glyph, round_button};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::AppContext as _;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, AnyWindowHandle, App, ClickEvent, Context, CursorStyle, DragMoveEvent, Entity, EventEmitter,
    ExternalPaths, FocusHandle, FontWeight, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, Render, SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription,
    Task, Window, WindowId, div, px, relative,
    white, Bounds, PathBuilder, Pixels, canvas,
};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};
use crate::design::{Form, Shaped};

mod chips;
mod corner;
mod details;
mod head;
mod keycaps;
pub(crate) mod offered;
mod open_button;
pub(crate) mod replies;
mod runs;
#[cfg(test)]
mod word_tests;
#[cfg(all(test, feature = "offscreen"))]
mod reduce_motion_tests;

/// The picture of the button that mutes an agent: the bell of the icon set (`assets::BELL`).
const BELL: &str = crate::assets::BELL;

/// What the user did in the rail.
#[derive(Clone, Debug, PartialEq)]
pub enum RailEvent {
    /// A tile: its card is shown, or put away when it is the one shown.
    Pick(Key),
    /// The card's own close button.
    Close,
    /// Show the pane in Cursio's window.
    Reveal(Key),
    Reply(Key, String),
    /// An option of the menu the agent shows was picked, and is sent at once.
    Choose(Key, usize),
    /// The same, from a click or a key: the answer is held for a moment, in
    /// which it can be taken back.
    Answer(Key, usize),
    /// Take back the answer that has not gone yet.
    Undo,
    /// Go to the agent after the one shown (`1`), or before it (`-1`).
    Step(i32),
    /// Esc, sent to the agent: stop what you are doing.
    Interrupt(Key),
    /// The user has seen what the agent said.
    Clear(Key),
    Flip,
    Dismiss,
    /// The pointer is on the rail, or is not: the shell looks for it now and
    /// then, and a test tells it. The sliver the rail shrinks to opens for it.
    Hover(bool),
    /// The button went down on the rail where nothing is to be clicked: it may
    /// be taken along the edge. The shell follows the pointer from here until
    /// the button comes up.
    Grab,
    /// An agent that does not say how it is is to be set up so that it does.
    SetUp(Key),
    /// An agent that runs outside Cursio: go back to its session in a tab here.
    Continue(Key),
    /// An agent that runs outside Cursio: send it away until it says something new.
    Forget(Key),
    /// The entry of a computer that cannot be reached: ask it again now.
    Retry(Key),
    /// The entry of the schedules' runs: this run (by its number) is opened as a tab, and read.
    OpenRun(Key, u64),
    /// The same entry: this run is read, and goes off the card.
    ReadRun(Key, u64),
    /// The same entry: every run that can be read is ("Mark all read").
    ReadAllRuns(Key),
    /// The pointer moved onto a tile while a card is already open: switch the
    /// open card to this agent without requiring another click.
    Peek(Key),
    /// The pointer came onto the tile at this place (counted from the top), or went off it: when it rests on a tile a
    /// bubble says what the tile is. It is heard where the shell does not look for the pointer itself (a test).
    Over(usize, bool),
    /// Files are dragged over the tile at this place (counted from the top), or have gone off it (none): the tile takes the lit square and the bubble
    /// says what letting go does. Said only for a tile that takes a drop (`rail::takes_a_drop`), and once for each change.
    Dropping(Option<usize>),
    /// Files were let go on the tile of this agent: its card opens with their paths in the reply, as words that nobody has sent.
    Drop(Key, Vec<std::path::PathBuf>),
}

/// What the rail's windows show.
pub struct RailState {
    pub theme: Theme,
    pub mono: SharedString,
    pub agents: Vec<Agent>,
    pub card: Option<Card>,
    pub side: Side,
    /// The rail is at rest, the sliver at the edge and not the pill: no card is open, and the pointer is elsewhere. What waits for the person is
    /// the one dot on the sliver and a plate that peeks out of it.
    pub tucked: bool,
    /// What peeks out of the strip for a moment: an agent that finished or asks (`rail::peek`). The plate with its tile and words is drawn in
    /// place of the strip while there is one.
    pub peek: Option<rail::peek::Peek>,
}

impl EventEmitter<RailEvent> for RailState {}

impl RailState {
    /// Whether the slot at `key` is pinned.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn is_pinned(&self, key: &Key) -> bool {
        rail::is_pinned(key)
    }

    /// Whether the slot at `key` is muted.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn is_muted(&self, key: &Key) -> bool {
        rail::is_muted(key)
    }

    /// Toggles the pinned state for `key` and re-sorts `self.agents`.
    pub fn toggle_pin(&mut self, key: &Key) -> bool {
        let pinned = rail::toggle_pin(key);
        rail::arrange(&mut self.agents);
        pinned
    }

    /// Toggles the muted state for `key` and re-sorts `self.agents`.
    pub fn toggle_mute(&mut self, key: &Key) -> bool {
        let muted = rail::toggle_mute(key);
        rail::arrange(&mut self.agents);
        muted
    }

    /// Goes to the other order of the slots (`Priority`, `Order`) and puts `self.agents` in it. The shell builds the list
    /// again from the window right after (`RailEvent::Step(0)`), which is what gives `Order` the order of the panes.
    pub fn toggle_sort(&mut self) -> rail::SortMode {
        let mode = rail::toggle_sort_mode();
        rail::arrange(&mut self.agents);
        mode
    }
}

fn emit(state: &Entity<RailState>, event: RailEvent, cx: &mut App) {
    state.update(cx, |_, cx| cx.emit(event));
}

/// The colour that says how an agent is, for a DOT, a ring or a fill: `waiting` and `done` are made to be seen at 3 to 1 on what they lie on.
/// Words are read at 4.5 to 1: they take `word_tone`.
pub fn tone(look: Look, theme: &Theme) -> Hsla {
    match look {
        Look::Working => theme.working(),
        Look::Waiting => theme.waiting,
        Look::Done => theme.done,
        Look::Error => theme.danger,
        Look::Idle => theme.text_faint,
    }
}

/// The colour that says how an agent is, for WORDS (a state word, a line of a tip, the words of a chip): `warn` where the dot is `waiting` and
/// `ok` where it is `done`, the two that are made to be read at 4.5 to 1, and the others as `tone` has them. `look_rules` refuses a dot's colour
/// given to `text_color`, so a new line of words is right by taking this.
pub fn word_tone(look: Look, theme: &Theme) -> Hsla {
    match look {
        Look::Waiting => theme.warn,
        Look::Done => theme.ok,
        other => tone(other, theme),
    }
}

/// How a row words how an agent stands: the word, and after it, where the program in its pane says how far it has got (`OSC 9;4`), the
/// percent. It is one line of words in the ink of the word, and no colour of its own.
fn worded(agent: &Agent) -> SharedString {
    worded_with(agent, agent.word().to_string())
}

/// Why an agent that needs the person does, where the window knows (`reason.rs`): the head of a card has room to say it after the bare word.
fn why_of(agent: &Agent) -> Option<crate::reason::Reason> {
    rail::reason_of(&agent.key).filter(|_| agent.look == Look::Waiting && agent.gone.is_none())
}

/// `worded` for the head of a card: the state's ONE word. Where `why_of` knows why the agent needs the person, the word has the reason as its tip
/// (`Needs you` over `a permission`) and is named for the scripts (`rail-reason-password`, `-answer`, `-permission`): the reason used to stand after the
/// word (`Needs you: a permission`), and the one line of the head, which is the quietest line of the card, has room for a word and not for a phrase.
fn worded_in_head(agent: &Agent, theme: Theme) -> gpui_kit::AnyElement {
    match why_of(agent) {
        Some(reason) => crate::probe::named(
            div().id("rail-state-why").flex_none().tooltip(widgets::tip(agent.word(), Some(reason.words()), None, theme)).child(worded(agent)),
            move || format!("rail-reason-{}", reason.slug()),
        )
        .into_any_element(),
        None => worded(agent).into_any_element(),
    }
}

/// `worded`, with `word` for how the agent stands.
fn worded_with(agent: &Agent, word: String) -> SharedString {
    match rail::progress_of(&agent.key) {
        Some(percent) => SharedString::from(format!("{word} {percent}%")),
        None => SharedString::from(word),
    }
}

// ---- the pill ------------------------------------------------------------

pub struct Pill {
    state: Entity<RailState>,
    focus: FocusHandle,
    /// Whether the signs of work are being moved. They move a step at a time,
    /// a frame of the pulse film each: a sign that asked the window for every
    /// frame there is would cost the app more than all the rest of it.
    ticking: bool,
    /// Where the top of the lit square is, in points from the top of the column of slots (`slot_top`): ONE plate that glides from the tile whose
    /// card was open to the one whose card is open now, on the Settle spring (`design::springs::SETTLE`, 135 ms to its far end). In points and
    /// not in slots, so that the spring's own measure of being at rest (a tenth of a unit) is a tenth of a point. None while no card is open on
    /// a tile that is seated.
    plate: Option<springs::Glide<1>>,
    /// The tile, counted from the top, that files are being dragged over, while they are: it takes the lit square, and the shell is told so that the bubble
    /// says what letting go does. It is let go of when the drag is over, whether the files were let go on the tile or went away.
    over: Option<usize>,
    /// What the shell was last told of `over`: it is told when the frame is drawn, so that a drag that goes from one tile to the next is one change.
    told: Option<usize>,
    /// Where the window of a host is now: the plate is drawn from the parts of this look, which the host moves with the window step by step. A pill that
    /// no host moves (a test) is the column in a window as big as it, with no card.
    at: Option<Rc<RefCell<PanelLook>>>,
    /// The card, which is a part of the plate: the host makes it with the window; a pill that has none makes it when the first card opens.
    card: Option<Entity<CardView>>,
    /// Whether a card was open when the plate was drawn last: the keyboard goes to the card when it opens, and back to the plate when it goes.
    card_was_open: bool,
    _watch: Subscription,
}

/// How often the sign of work in the rail is drawn again: one frame of the pulse's film (`Motion::PULSE_FPS` a second, as every other loop of the window asks), since the light of the sign
/// changes in every frame of its turn (`work_motion::sign_level`); a beat that came more often would cost more than it shows. `beat` stretches it where the machine is on its battery.
const TICK: Duration = Duration::from_millis(42);

/// The time between two beats now: `TICK` at the full pace of the loops, longer where `Motion::paced` says the machine should go slower.
fn beat() -> Duration {
    let (full, now) = (crate::widgets::Motion::PULSE_FPS, crate::widgets::Motion::paced(crate::widgets::Motion::PULSE_FPS));
    if now >= full { TICK } else { TICK.mul_f32(full / now.max(1.0)) }
}

/// The mark that tells an agent at work in the rail: the sign of every other place (`work_motion::mark`), `sign` big, drawn at the time `clock` of the rail's own loop.
fn work_sign(sign: crate::work_motion::Size, theme: Theme, clock: Duration) -> gpui_kit::AnyElement {
    crate::work_motion::mark(crate::work_motion::Place::Rail, sign, false, theme.working(), crate::work_motion::Beat::Rail(clock))
}

impl Pill {
    pub fn new(state: Entity<RailState>, cx: &mut Context<Self>) -> Self {
        let watch = cx.observe(&state, |this, _, cx| {
            this.keep_moving(cx);
            cx.notify();
        });
        let focus = cx.focus_handle();
        let mut this = Pill {
            state,
            focus,
            ticking: false,
            plate: None,
            over: None,
            told: None,
            at: None,
            card: None,
            card_was_open: false,
            _watch: watch,
        };
        this.keep_moving(cx);
        this
    }

    /// The plate of a host: drawn where the host's window is (`at`), with the card that the host made with the window.
    fn hosted(mut self, at: Rc<RefCell<PanelLook>>, card: Entity<CardView>) -> Self {
        self.at = Some(at);
        self.card = Some(card);
        self
    }

    /// Where the column and the card are in the window now.
    fn parts(&self, side: Side, window: &Window) -> rail::plate::Parts {
        if let Some(parts) = self.at.as_ref().and_then(|at| at.borrow().parts) {
            return parts;
        }
        let size = window.viewport_size();
        let frame = Frame { x: 0.0, y: 0.0, w: f64::from(f32::from(size.width)), h: f64::from(f32::from(size.height)) };
        rail::plate::plate(frame, None, side).parts
    }

    /// Makes the card when the first one opens, and puts the keyboard where it belongs: in the card while one is open (the window is one, so
    /// what the plate takes for itself must not be taken from the card's reply), and with the plate when it is not.
    fn keep_the_card(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if open && self.card.is_none() {
            let state = self.state.clone();
            self.card = Some(cx.new(|cx| CardView::new(state, window, cx)));
        }
        if open != self.card_was_open {
            self.card_was_open = open;
            let focus = match (&self.card, open) {
                (Some(card), true) => card.read(cx).focus_handle(),
                _ => self.focus.clone(),
            };
            window.focus(&focus, cx);
        } else if !self.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key.as_str() == "escape" {
            let event = match self.state.read(cx).card.as_ref() {
                Some(card) if card.pending.is_some() => RailEvent::Undo,
                Some(_) => RailEvent::Close,
                None => RailEvent::Dismiss,
            };
            cx.stop_propagation();
            emit(&self.state, event, cx);
        }
    }

    /// Files that are dragged over the pill are over the tile at `ix` (when `over`), or are no longer. Each tile that takes a drop says it at each move of the
    /// pointer, the one that lost it and the one that has it, in whatever order; the shell is told by the frame that follows (`render`), once for the change.
    fn dragged_over(&mut self, ix: usize, over: bool, cx: &mut Context<Self>) {
        let now = match (over, self.over) {
            (true, Some(at)) if at == ix => return,
            (true, _) => Some(ix),
            (false, Some(at)) if at == ix => None,
            (false, _) => return,
        };
        self.over = now;
        cx.notify();
    }

    /// Whether any ring has something to show by moving: the tile of an agent at work, and only a tile that is drawn. An agent that waits
    /// for an answer is a dot that stays (`mark::Status::Needs`), one that is muted has no mark, and the agents that the `+N` chip counts or
    /// that another pane began have no tile of their own, so a beat for any of them redraws a pill that looks as it did. At rest the rail is the
    /// sliver, which draws no ring (and a plate that peeks out of it is a tile that is done or asks), so no beat is wanted for the work behind it.
    fn moving(&self, cx: &App) -> bool {
        if !crate::widgets::moves() {
            return false;
        }
        let state = self.state.read(cx);
        if state.tucked {
            return false;
        }
        let heads = rail::heads(&state.agents);
        let (shown, _) = rail::seats(heads.len());
        heads.iter().take(shown).any(|agent| matches!(status_of(agent), Some(crate::mark::Status::Working)))
    }

    /// Starts the beat if there are signs that move and it is still, and
    /// lets it stop when there are none.
    fn keep_moving(&mut self, cx: &mut Context<Self>) {
        if self.ticking || !self.moving(cx) {
            return;
        }
        self.ticking = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(beat()).await;
                let go = this.update(cx, |this, cx| {
                    if !this.moving(cx) {
                        this.ticking = false;
                        return false;
                    }
                    cx.notify();
                    true
                });
                if !go.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }
}

/// What an agent is told by: the picture that was chosen for it, else the logo
/// of the program it is, else its letters.
fn face_of(agent: &Agent) -> Face {
    match (agent.mark.glyph_path(), agent.logo()) {
        (Some(path), _) => Face::Glyph(path),
        (None, Some(path)) => Face::Logo(path),
        (None, None) => Face::Initials(agent.monogram()),
    }
}

/// How an agent stands, as the one mark of its tile. What finished or failed stays on the rail until it is seen, so it is news; an agent that
/// is muted does not pull the rail open, and carries none.
fn status_of(agent: &Agent) -> Option<crate::mark::Status> {
    if agent.is_muted() { None } else { crate::notify::marks::status_of(agent.look, true) }
}

/// The tile of an agent, `size` across: the one every surface has (`mark::tile_with`), with `status` at its corner. An agent that runs
/// outside Cursio, and the entry of a computer that cannot be reached, sit in a quiet well with their glyph in it and say nothing at
/// the corner: little or nothing is known of how they are, and the quieter the glyph, the less.
///
/// `bare` is for the tile whose slot is lit as the open one (build161 item 3, the landing's open tile is ONE lighter square): where the tile has only
/// the neutral ground that every agent without a colour has (`tile_fill`), it is not drawn, and the glyph stands on the lit plate. A tile of a colour
/// keeps its colour: the colour is what tells it.
fn rail_tile(agent: &Agent, size: f32, status: Option<crate::mark::Status>, theme: Theme, clock: Duration, bare: bool) -> gpui_kit::Div {
    use crate::theme::mix;
    if agent.gone.is_none() && agent.outside.is_none() {
        let paint = widgets::card_painted(widgets::Place::square(size), agent.tint(), &face_of(agent), true, theme);
        // The tile of the strip wears the strip's own mark at its corner (`corner`: a disc cut out of the tile, and a ring where a person is wanted); the small
        // tiles of a list (a pane under another, a helper) keep the small dot that every tile has.
        let own = size >= TILE as f32;
        let shown = status.filter(|_| !own);
        let tile = if tile_fill(bare, &paint, theme).is_none() {
            open_tile(size, paint, face_of(agent), shown, theme, clock)
        } else {
            crate::mark::tile_with(size, agent.tint(), face_of(agent), shown, theme, move |sign| work_sign(sign, theme, clock))
        };
        // An agent that sleeps is a quieter tile with a crescent at its corner, in the place of the disc of the others: it asks for no one. What it finished and nobody has seen is news and keeps its
        // disc (a result that waited for the person's return would turn into a crescent after half an hour, and the rail would no longer tell which of them to read), over the quiet tile.
        let sleeps = agent.sleeping().filter(|_| own);
        let disc = |status| corner::view(status, theme, design::fill(&theme, Tone::Floating), || work_sign(crate::work_motion::Size::Tile, theme, clock));
        return match (sleeps, status.filter(|_| own)) {
            // Neither the crescent nor the disc is a child of the quiet tile: it would be as quiet as the tile.
            (Some(sleep), status) => div()
                .relative()
                .size(px(size))
                .flex_none()
                .child(tile.when(!bare, |tile| tile.opacity(crate::mark::SLEEP_TILE)))
                .child(match status {
                    Some(status) => disc(status).into_any_element(),
                    None => corner::moon(sleep, theme, design::fill(&theme, Tone::Floating), format!("rail-moon-{}", agent.key.1)).into_any_element(),
                }),
            (None, Some(status)) => tile.child(disc(status)),
            (None, None) => tile,
        };
    }
    let well = widgets::quiet_tile(theme);
    let logo = agent.logo().filter(|_| agent.gone.is_none());
    // What the glyph is drawn in on the well is what the one painter says of this agent's mark (`widgets::card_painted`: the `agent_icons` look, which in the plain look is the text's own colour
    // for every agent), so that a mark outside the strip is not the one place that wears a brand colour where every other draws white on grey.
    let own = || {
        let face = match logo {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(agent.monogram()),
        };
        widgets::card_painted(widgets::Place::square(size), agent.tint(), &face, true, theme).on
    };
    let ink = if agent.gone.is_some() {
        mix(theme.text_dim, well, 0.5)
    } else if agent.outside.as_ref().is_some_and(|outside| outside.quiet_secs.is_some()) {
        mix(own(), well, 0.45)
    } else {
        own()
    };
    let face = match logo {
        Some(path) => glyph(path, crate::controls::in_tile(size), ink).into_any_element(),
        None => SharedString::from(agent.monogram()).into_any_element(),
    };
    div()
        .relative()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::of_side(size))
        .when(!bare, |tile| tile.bg(well))
        .text_size(px(size * 0.36))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink)
        .child(face)
}

/// What a tile of the pill is filled with: its own ground, or none where it is the OPEN one (`bare`) and its ground is only the neutral one of every
/// agent that has no colour of its own. The lit plate under it is then the one square, with the glyph on it, as the landing's open tile is
/// (`rail.css`: one lighter square and a 1 px ring), and not a plate with a darker card inside it (his picture 17). A tile of a colour is filled
/// with it whether it is open or not. (build161 item 3.)
fn tile_fill(bare: bool, paint: &widgets::Painted, theme: Theme) -> Option<Hsla> {
    if bare && neutral_ground(paint, theme) { None } else { Some(paint.plate) }
}

/// Whether a tile's paint is the neutral ground and no colour of an agent: the quiet well itself (what `painted` makes of every mark in the plain look, and in the colour
/// look of a mark with no colour or one whose colour is not seen on the well as it is).
fn neutral_ground(paint: &widgets::Painted, theme: Theme) -> bool {
    paint.plate == widgets::quiet_tile(theme)
}

/// The tile of the agent whose slot is the open one, with no ground, no rim and no lift of its own: the glyph and the mark at the corner (a dot, or
/// the sign of work) are where `mark::tile_at` puts them on the tile that has a ground.
fn open_tile(
    size: f32,
    paint: widgets::Painted,
    face: Face,
    status: Option<crate::mark::Status>,
    theme: Theme,
    clock: Duration,
) -> gpui_kit::Div {
    use crate::mark::Status;
    let paint = widgets::Painted { plate: gpui_kit::hsla(0.0, 0.0, 0.0, 0.0), shaded: false, card: None, ..paint };
    let dot = status.filter(|status| *status != Status::Working).map(|status| status.colour(theme));
    let tile = widgets::tile_painted(size, paint, face, dot);
    match status {
        Some(Status::Working) => {
            let sign = crate::work_motion::Size::of_tile(size);
            tile.child(div().absolute().top(px(-sign.out())).right(px(-sign.out())).child(work_sign(sign, theme, clock)))
        }
        _ => tile,
    }
}

/// The tile of an agent at the head of the Schedules card, the one the pill has: how it stands is said in the line under its name, so the tile
/// has no mark of its own. (An agent's own card has the bare mark, `bare_mark`.)
fn badge(agent: &Agent, theme: Theme) -> gpui_kit::Div {
    rail_tile(agent, HEADER as f32 - 2.0, None, theme, Duration::ZERO, false)
}

/// The mark of an agent at the head of its card: the picture alone, `ICON_LARGE` across, with no tile under it. The tile is the pill's, beside the card, and
/// the card said it again at 36 points, so that the head's first thing said nothing that was not just seen; here the mark only says whose card it is. It is
/// drawn in the ink that the one painter gives the mark everywhere (`widgets::card_painted`: in the plain look the text's own colour, as on every tile, and not the agent's brand colour
/// that this head alone wore), and an entry of a computer that cannot be reached is in the quiet ink.
fn bare_mark(agent: &Agent, theme: Theme) -> gpui_kit::Div {
    let size = crate::controls::ICON_LARGE;
    let face = face_of(agent);
    let ink = if agent.gone.is_some() { theme.text_faint } else { widgets::card_painted(widgets::Place::square(size), agent.tint(), &face, true, theme).on };
    let holder = div().size(px(size)).flex_none().flex().items_center().justify_center();
    match face {
        Face::Initials(letters) => holder.text_size(px(size * 0.6)).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(SharedString::from(letters)),
        Face::Glyph(path) | Face::Logo(path) => holder.child(glyph(path, crate::controls::ICON_LARGE, ink)),
    }
}

/// The colour of a limit's bar and arc, from how full it is and whether it is going faster than its time.
fn limit_tone(part: &crate::limits::Part, theme: &Theme) -> Hsla {
    level_tone(rail::Level::of(part), theme)
}

/// The colour of a limit that is this full.
fn level_tone(level: rail::Level, theme: &Theme) -> Hsla {
    match level {
        rail::Level::Danger => theme.danger,
        rail::Level::Warn => theme.warn,
        rail::Level::Ok => theme.ok,
    }
}

/// The item of an agent in the pill: a `DOT` (40) square with the agent's tile (`TILE`, 32) at its middle and how the agent stands as one mark
/// at the tile's corner. Where the pointer is on its slot (`group`) the square takes a tone. The one whose card is open is lit by the pill's plate
/// (`lit_plate`, one piece that glides from tile to tile) with the glyph on it: a tile that has only the neutral ground has none of its own then
/// (`tile_fill`), as the landing's open tile is (build161 item 3). `ground` is how much of its own ground the tile has (`ground_of`): all of it (1),
/// none (0: the plate is under it), or a part while the plate goes by, which is the tile with its ground, as clear as the plate is far, under the
/// tile without. It has ONE dot, its own: the panes that stand under it (see `rail::arrange`) and the helpers it told of have no dot on the tile, their one
/// row is in its card (`kids_view`), and the number of them at work is the one thing the tile says of them.
fn item(
    agent: &Agent,
    chip: Option<&str>,
    ground: f32,
    group: &SharedString,
    theme: Theme,
    clock: Duration,
) -> gpui_kit::Div {
    let hover = design::hover(&theme, Tone::Floating);
    let tile_with = |bare: bool| {
        // The tile whose card is open has no ground of its own when it has only the neutral one: the lit plate is the one square (`tile_fill`).
        let mut tile = rail_tile(agent, TILE as f32, status_of(agent), theme, clock, bare);
        // The computer it is on, when that is not this Mac: a few letters on the tile's top left corner, for the same pane number and the same
        // program on two computers are two items that look alike. (build161 item 2: they stand on the TILE's corners, as the state's dot and the
        // sign of work do, and not on the slot's, which are 4 points farther out now that the tile is a size up in it.)
        if let Some(chip) = chip {
            tile = tile.child(
                div()
                    .absolute()
                    .left(px(-STANDS_OUT))
                    .top(px(-STANDS_OUT))
                    .h(px(14.0))
                    .min_w(px(14.0))
                    .px(px(3.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(crate::design::Form::Chip)
                    .bg(theme.text_dim)
                    .text_size(px(8.0))
                    .line_height(px(10.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.overlay)
                    .child(SharedString::from(chip.to_string())),
            );
        }
        // The helpers it has at work (the subagents it told of and the panes it began): how many, as a number on the lower right corner of its tile.
        let helpers = agent.helpers_at_work();
        if helpers > 0 {
            tile = tile.child(
                div()
                    .absolute()
                    .right(px(-STANDS_OUT))
                    .bottom(px(-STANDS_OUT))
                    .h(px(16.0))
                    .min_w(px(16.0))
                    .px(px(2.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(crate::design::Form::Round)
                    // accent: press — the number badge of the notch
                    .bg(theme.accent)
                    .text_size(px(9.5))
                    .line_height(px(12.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.on_fill)
                    .child(SharedString::from(helpers.min(99).to_string())),
            );
        }
        tile
    };
    let tile = if ground <= 0.0 {
        tile_with(true)
    } else if ground >= 1.0 {
        tile_with(false)
    } else {
        // The plate is coming to this tile or leaving it: the tile with its ground as clear as the plate is far, UNDER the tile without, so the ground goes as the plate
        // comes and is back as it has gone, and is not taken away in one frame half way. The tile without is over it and whole, so its glyph and its mark are never
        // seen through a ground that is half there (the other way round, the glyph is drawn twice at half and goes grey, and the dot gets a dark rim).
        div()
            .relative()
            .size(px(TILE as f32))
            .flex_none()
            .child(div().absolute().top_0().left_0().opacity(ground).child(tile_with(false)))
            .child(tile_with(true))
    };
    div()
        .relative()
        .size(px(DOT as f32))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .shaped(crate::design::Form::Control)
        .when(ground > 0.0, |this| this.group_hover(group.clone(), move |style| style.bg(hover)))
        .child(tile)
}

/// The ring of the open tile's plate, a point inside its edge: the design's edge (7 per cent of the text) of the plate's OWN colour, so it stands on the
/// text's side of the plate, a little lighter on a dark look and a little darker on a light one, as the landing's is (white at 16 per cent on its lit tile).
/// The edge of the pill's tone (`design::edge(.., Floating)`) would be between the pill and the plate, and so no line against the plate at all.
fn open_ring(theme: &Theme) -> Hsla {
    design::edge_on(theme, design::selected(theme, Tone::Floating))
}

/// How far a slot's square stands in from the left of the column of slots: the column is `PILL_WIDTH - 2` wide and the square is `DOT`.
fn plate_left() -> f32 {
    (PILL_WIDTH as f32 - 2.0 - DOT as f32) / 2.0
}

/// How far from the top of the column of slots slot `ix` begins, in points: the slots are `DOT` high with `DOT_GAP` between.
fn slot_top(ix: usize) -> f32 {
    ix as f32 * slot_pitch()
}

/// The distance from one slot to the next, in points.
fn slot_pitch() -> f32 {
    (DOT + rail::DOT_GAP) as f32
}

/// The lit square of the open tile: a `DOT` plate in the tone of what is picked with a point of ring inside its edge, standing in the column of the slots
/// with its top `top` points from the top of the column (`slot_top`: on a slot, or on its way from one to the next). It is drawn first, so the slots and
/// their tiles are over it, and it is the same square a slot drew for itself when it was the open one.
fn lit_plate(top: f32, theme: Theme) -> gpui_kit::Div {
    div()
        .absolute()
        .left(px(plate_left()))
        .top(px(top))
        .size(px(DOT as f32))
        .shaped(crate::design::Form::Control)
        .selected_tone(&theme, Tone::Floating)
        .shadow(vec![design::edge_ring(open_ring(&theme))])
}

/// How near the lit square must be to a tile for the tile to have no ground of its own, in slots: within a third of a slot (14 points of 46), where the square is most of the
/// way over the tile, and so the tiles that the square is between show it, for the ground that would hide it is not yet whole.
const GROUND_GONE_WITHIN: f32 = 0.3;

/// How far the lit square must be from a tile for the tile to have all of its ground, in slots: nine tenths of a slot, so the tile that the square has left has its ground
/// back as the square arrives at the next one, and a tile that is a whole slot away is exactly as it is at rest.
const GROUND_BACK_BEYOND: f32 = 0.9;

/// How much of its own ground the tile of slot `ix` has when the top of the lit square is `top` points down the column (none when no card is open): 1 for all of it,
/// 0 for none. The square is under the tiles, so a tile that is drawn with its ground hides it, and the ground goes (and comes back) over the part of the way that the
/// square is near, so that the tiles the square passes do not lose their ground in one frame and the one it comes to is the same as when the square is at rest.
fn ground_of(top: Option<f32>, ix: usize) -> f32 {
    let Some(top) = top else { return 1.0 };
    let apart = (top - slot_top(ix)).abs() / slot_pitch();
    let far = ((apart - GROUND_GONE_WITHIN) / (GROUND_BACK_BEYOND - GROUND_GONE_WITHIN)).clamp(0.0, 1.0);
    far * far * (3.0 - 2.0 * far)
}

/// How far the letters of a computer and the number of helpers stand out of the corner of the tile they are on (the sign of work is 5 out
/// of its corner too). Not called `CORNER`: the corner lint (`look_rules`) finds a const by its name across the program, and a second `CORNER` of
/// another value makes the cards' `anatomy::CORNER` ambiguous for it.
const STANDS_OUT: f32 = 5.0;

/// A slot of the pill: the item of an agent, which is all of it: what the tile is, is told by the bubble that comes when the
/// pointer rests on it (`TipView`), and not by words under it. The whole slot is what the pointer picks. The tile whose card is open
/// has no tooltip: a tooltip is drawn inside the window it hangs from, which is the pill's own 68 points, and was cut at its edge
/// (his picture 17); the card has its own close.
fn slot(
    ix: usize,
    agent: &Agent,
    chip: Option<&str>,
    ground: f32,
    theme: Theme,
    clock: Duration,
) -> Stateful<gpui_kit::Div> {
    let group = SharedString::from(format!("rail-slot-{ix}"));
    crate::probe::named(
        div()
            .id(("agent", ix))
            .group(group.clone())
            .w_full()
            .h(px(DOT as f32))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .child(item(agent, chip, ground, &group, theme, clock)),
        move || format!("rail-slot-{}", ix + 1),
    )
}

/// What GPUI calls the hands of the rail (`rail::hand` says which one is worn where).
fn cursor_of(hand: rail::Hand) -> CursorStyle {
    match hand {
        rail::Hand::Open => CursorStyle::OpenHand,
        rail::Hand::Closed => CursorStyle::ClosedHand,
        rail::Hand::Pointing => CursorStyle::PointingHand,
    }
}

/// The sliver the rail rests as: a thin tab of glass against the edge, 8 points wide and 126 tall, with ONE dot on it while something waits for the person (an agent that
/// asks, or one that failed and nobody has seen: `rail::sliver_dot`) and nothing on it otherwise. It says nothing of how many agents there are or of what they do: a finish
/// is told by a peek (`rail::peek`), and the pointer on it opens the pill. The tab has the pill's corner, and the half of it that lies at the edge is not in the window: what
/// is seen is flat against the screen, and round inward. It draws nothing that moves, so it asks for no frame. Its glass is the soft glass of a light look (`design::soft_glass`: a grey
/// of the look's own that the window behind shows through, with a hairline) and the pill's own fill on a dark look; the dot has the pill's fill under it where the tab is not that.
fn sliver(dot: Option<crate::mark::Status>, side: Side, theme: Theme) -> gpui_kit::Div {
    let r = rail::SLIVER_WIDTH as f32 / 2.0;
    let glass = design::soft_glass::soft_glass(&theme);
    let tab = div()
        .absolute()
        .top_0()
        .w(px(rail::SLIVER_WIDTH as f32 + r))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .shaped(crate::design::Form::Chip)
        .bg(glass.fill)
        .when_some(glass.line, |this, line| this.shadow(vec![design::edge_ring(line)]));
    // The room for the dot is what is seen: the half at the edge is not.
    let tab = match side {
        Side::Left => tab.left(px(-r)).pl(px(r)),
        Side::Right => tab.right(px(-r)).pr(px(r)),
    };
    let tab = tab.when_some(dot, |this, status| {
        let dot = crate::probe::named(widgets::dot(status.colour(theme), rail::SLIVER_DOT as f32), || "rail-sliver-dot".into());
        match glass.halo {
            Some(halo) => this.child(
                div().size(px(rail::SLIVER_WIDTH as f32)).flex_none().flex().items_center().justify_center().shaped(crate::design::Form::Round).bg(halo).child(dot),
            ),
            None => this.child(dot),
        }
    });
    // The glass is as big as the sliver's window less its margins; the part of the tab that is not seen is cut off. `Pill::render` puts it against the edge and in the middle of the window.
    let seen = div().relative().flex_none().w(px(rail::SLIVER_WIDTH as f32)).h(px(rail::SLIVER_HEIGHT as f32)).overflow_hidden();
    crate::probe::named(seen.child(tab), || "rail-sliver".into())
}

/// How far the words of a peek stand in from the corner of the plate that faces the screen, and from the column of the tile.
const PEEK_OUTER: f32 = 12.0;
const PEEK_INNER: f32 = 2.0;

/// What peeks out of the rail's rest: the plate, with the agent's tile in its column and, beside the tile, its name and how it stands (`rail::peek::words`). A press
/// on it opens the agent's card; the pointer on it keeps it up. The plate under it is the one that the pill and its card stand on (`plate_layer`), made wider.
fn peek_view(
    peek: &rail::peek::Peek,
    agent: &Agent,
    parts: rail::plate::Parts,
    side: Side,
    theme: Theme,
    clock: Duration,
    pill: Entity<RailState>,
) -> gpui_kit::Div {
    let said = rail::peek::words(peek, agent);
    let (column, room, body) = (parts.column, parts.card, parts.body());
    let key = agent.key.clone();
    let group = SharedString::from("rail-peek-tile");
    let tile = div()
        .absolute()
        .left(px(column.x as f32))
        .top(px(column.y as f32))
        .w(px(column.w as f32))
        .h(px(column.h as f32))
        .flex()
        .items_center()
        .justify_center()
        .child(div().group(group.clone()).child(item(agent, None, 1.0, &group, theme, clock)));
    let words = div()
        .absolute()
        .left(px(room.x as f32))
        .top(px(room.y as f32))
        .w(px(room.w as f32))
        .h(px(room.h as f32))
        .flex()
        .flex_col()
        .justify_center()
        .overflow_hidden();
    // The corner that faces the screen is round: the words keep clear of it, and stand close to the column.
    let words = match side {
        Side::Right => words.pl(px(PEEK_OUTER)).pr(px(PEEK_INNER)),
        Side::Left => words.pl(px(PEEK_INNER)).pr(px(PEEK_OUTER)),
    }
    .child(crate::probe::named(
        div().w_full().truncate().text_size(px(12.5)).line_height(px(16.0)).font_weight(crate::theme::medium()).text_color(theme.text).child(SharedString::from(said.first)),
        || "rail-peek-first".into(),
    ))
    .child(crate::probe::named(
        div().w_full().truncate().text_size(px(11.0)).line_height(px(14.0)).text_color(theme.text_dim).child(SharedString::from(said.second)),
        || "rail-peek-second".into(),
    ));
    // The whole plate is what is pressed.
    let hit = div()
        .id("rail-peek")
        .absolute()
        .left(px(body.x as f32))
        .top(px(body.y as f32))
        .w(px(body.w as f32))
        .h(px(body.h as f32))
        .cursor(cursor_of(rail::hand(true, rail::carried())))
        .on_click(move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Pick(key.clone()), cx));
    // The plate is laid out in the window that it ends in, and its window is drawn in while it grows out of the notch's (`Host::glide`): a box of that size, which `Pill::render`
    // puts against the edge and in the middle of the window along it, so that the plate does not slide while the window changes its height.
    let (w, h) = (body.w + PAD, body.h + 2.0 * PAD);
    div()
        .relative()
        .flex_none()
        .w(px(w as f32))
        .h(px(h as f32))
        .child(plate_layer(&theme, parts, side))
        .child(tile)
        .child(words)
        .child(crate::probe::named(hit, || "rail-peek".into()))
}

fn forget_pill_probes() {
    for prefix in ["rail-slot-", "rail-more", "rail-lit", "rail-peek", "rail-sliver"] {
        crate::probe::forget_named(prefix);
    }
}

fn forget_tip_probes() {
    // `rail-tip` and the lines of it, `rail-tip-1` ...
    crate::probe::forget_named("rail-tip");
}

fn forget_card_probes() {
    for prefix in [
        "rail-card",
        "rail-setup",
        "rail-ask-",
        "rail-continue",
        "rail-forget",
        "rail-retry",
        "rail-open",
        "rail-stop",
        "rail-seen",
        "rail-send",
        "rail-reply",
        "rail-close",
        "rail-dismiss",
        "rail-flip",
        "rail-pin",
        "rail-mute",
        "rail-sort",
        "rail-kid",
        "rail-undo",
        "rail-send-now",
        "inbox-",
    ] {
        crate::probe::forget_named(prefix);
    }
}

impl Render for Pill {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        forget_pill_probes();
        let card_open = self.state.read(cx).card.is_some();
        self.keep_the_card(card_open, window, cx);
        let state = self.state.read(cx);
        let theme = state.theme;
        // A pane that another one began has no tile: it is a dot on its parent's, and a line in its parent's card. The
        // tile of the one whose card is open is the one it stands under.
        let agents = rail::heads(&state.agents);
        let open = state.card.as_ref().map(|card| rail::head_of(&state.agents, &card.agent.key));
        let (tucked, side) = (state.tucked, state.side);
        // An agent that peeks out of the strip: its plate is drawn in place of the strip while it is up. One that is no longer on the rail has nobody to say.
        let peeking = state.peek.as_ref().and_then(|peek| {
            let agent = state.agents.iter().find(|agent| agent.key == peek.key)?;
            Some((peek.clone(), agent.clone()))
        });
        // The one dot of the sliver says that something waits: an ask first, then a failure that nobody has seen. It is drawn as the pill's own tile is.
        let dot = rail::sliver_dot(&rail::Tally::of(&state.agents)).and_then(|look| crate::notify::marks::status_of(look, true));
        let (shown, more) = rail::seats(agents.len());
        let pill = self.state.clone();
        // The signs of the rail turn by the motion clock that every sign of the window reads, so that the rail and the tabs light their dots together.
        let clock = if crate::widgets::moves() { crate::widgets::clock_elapsed() } else { Duration::ZERO };
        // The lit square: one plate, on the tile whose card is open. It comes where it is to be at once, and goes from tile to tile along the pill.
        let now = widgets::now();
        // Files that were dragged over a tile are over, let go or gone from the rail: the tile lets go of the square, and the shell is told (a drag that leaves a
        // window says nothing but that the window is drawn again).
        if self.over.is_some() && !cx.has_active_drag() {
            self.over = None;
        }
        if self.over != self.told {
            self.told = self.over;
            let (state, over) = (self.state.clone(), self.over);
            cx.defer(move |cx| emit(&state, RailEvent::Dropping(over), cx));
        }
        // The tile that files are over takes the square, and gives it back to the open card's when they go.
        let lit = self.over.filter(|ix| *ix < shown).or_else(|| open.as_ref().and_then(|key| agents.iter().take(shown).position(|agent| &agent.key == key)));
        match (lit, self.plate.as_mut()) {
            (Some(ix), Some(plate)) => plate.retarget([slot_top(ix)], now),
            (Some(ix), None) => self.plate = Some(springs::Glide::resting(springs::SETTLE, [slot_top(ix)], now)),
            (None, _) => self.plate = None,
        }
        let plate_top = self.plate.as_ref().map(|plate| plate.drawn(now)[0]);
        if self.plate.as_ref().is_some_and(|plate| plate.wants_frame(now)) {
            window.request_animation_frame();
        }

        // Where the pointer is, the shell looks for itself: a window that is
        // not the one in front, and is redrawn all the time, is told by the
        // toolkit that the pointer is on it long after it has left.
        let root = div()
            .id("rail")
            .size_full()
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::on_key));
        // The button went down where nothing is to be clicked: the rail may
        // be taken along the edge from here.
        let root = root.on_mouse_down(MouseButton::Left, {
            let pill = pill.clone();
            move |_, _, cx| emit(&pill, RailEvent::Grab, cx)
        });
        // The glass takes the rail along the edge under a press, and wears the hand that says so; a tile is picked by a press and keeps
        // the pointing one; while a hand carries the rail it is closed wherever the pointer is (`rail::hand`).
        let carried = rail::carried();
        if tucked {
            // What rests lies against the edge, and its window has no margin there. What is drawn in it is as big as it is in the window it ends in, and stands against the edge and in
            // the middle of the window along it, so that it does not slide while the window grows or shrinks into the look of another (`Host::glide`).
            let root = root.relative().overflow_hidden().flex().items_center();
            let root = match side {
                Side::Left => root.justify_start(),
                Side::Right => root.justify_end(),
            };
            if let Some((peek, agent)) = peeking {
                return root.child(peek_view(&peek, &agent, self.parts(side, window), side, theme, clock, pill.clone()));
            }
            return root.child(sliver(dot, side, theme).cursor(cursor_of(rail::hand(false, carried))));
        }

        let chips = rail::host_chips(&agents);
        let circles = agents.iter().take(shown).enumerate().map(|(ix, agent)| {
            let key = agent.key.clone();
            let ground = ground_of(plate_top, ix);
            let pill = pill.clone();
            let hover_pill = pill.clone();
            let hover_key = key.clone();
            let drop_pill = pill.clone();
            let drop_key = key.clone();
            let takes = rail::takes_a_drop(agent);
            slot(ix, agent, chips[ix].as_deref(), ground, theme, clock)
                .cursor(cursor_of(rail::hand(true, carried)))
                // Files dragged over the tile light it, and files let go on it go to its reply. Only a tile whose card has a reply listens: a drop on another
                // is left to the window, as a drop on any other glass is.
                .when(takes, |this| {
                    this.on_drag_move::<ExternalPaths>(cx.listener(move |this, event: &DragMoveEvent<ExternalPaths>, _, cx| {
                        this.dragged_over(ix, event.bounds.contains(&event.event.position), cx);
                    }))
                    .on_drop(move |dropped: &ExternalPaths, _, cx| {
                        emit(&drop_pill, RailEvent::Drop(drop_key.clone(), dropped.paths().to_vec()), cx);
                    })
                })
                .on_hover(move |&hovered, _, cx| {
                    emit(&hover_pill, RailEvent::Over(ix, hovered), cx);
                    if hovered {
                        emit(&hover_pill, RailEvent::Peek(hover_key.clone()), cx);
                    }
                })
                .on_click(move |_: &ClickEvent, _, cx| {
                    emit(&pill, RailEvent::Pick(key.clone()), cx)
                })
        });

        // The chip that says how many more there are is a slot like the others, and says the number and no word.
        let rest = div().w_full().h(px(DOT as f32)).flex_none().flex().flex_col().items_center().child(crate::probe::named(
            div()
                .size(px(DOT as f32))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .shaped(crate::design::Form::Control)
                .bg(design::hover(&theme, Tone::Floating))
                .text_size(px(11.5))
                .font_weight(crate::theme::medium())
                .text_color(theme.text_dim)
                .child(SharedString::from(format!("+{more}"))),
            || "rail-more".into(),
        ));

        // The column of tiles has no surface of its own: it stands on the plate, where the host's window says.
        let parts = self.parts(side, window);
        let capsule = div()
            .absolute()
            .left(px(parts.column.x as f32))
            .top(px(parts.column.y as f32))
            .w(px(PILL_WIDTH as f32))
            .h(px(rail::pill_height(agents.len()) as f32))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .py(px(PILL_PAD as f32))
            .cursor(cursor_of(rail::hand(false, carried)))
            .when(shown > 0, |this| {
                this.child(
                    div()
                        // The width of what the capsule holds: a slot is as wide as that.
                        .w(px(PILL_WIDTH as f32 - 2.0))
                        .relative()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(DOT_GAP as f32))
                        // The lit square is the first thing in the column, so that every slot and its tile are drawn over it.
                        .when_some(plate_top, |this, top| this.child(crate::probe::named(lit_plate(top, theme), || "rail-lit".into())))
                        .children(circles)
                        .when(more > 0, |this| this.child(rest)),
                )
            });

        // The card is the column widened: the same plate under it. It is laid out at its own width, from the side the plate stands against, and the
        // room it is given clips it, so that it comes out of the column as the plate widens and goes back into it as the plate narrows.
        let card = self.card.clone().filter(|_| card_open).map(|card| {
            let room = parts.card;
            let margin = PAD as f32;
            let laid = div().absolute().top(px(-margin)).w(px(CARD_WIDTH as f32)).h(px(room.h as f32 + 2.0 * margin)).child(card);
            let laid = match side {
                Side::Left => laid.left(px(-margin)),
                Side::Right => laid.right(px(-margin)),
            };
            div()
                .absolute()
                .left(px(room.x as f32))
                .top(px(room.y as f32))
                .w(px(room.w as f32))
                .h(px(room.h as f32))
                .overflow_hidden()
                // A press in the card is the card's: it does not take the plate along the edge.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(laid)
        });
        root.relative().child(plate_layer(&theme, parts, side)).child(capsule).children(card)
    }
}

/// What the plate is filled with and edged with: on a light look the soft glass of words and its hairline, on a dark look the floating tone and its ring (`design::soft_glass`).
fn plate_tones(theme: &Theme) -> (Hsla, Hsla) {
    let glass = design::soft_glass::soft_glass_for_words(theme);
    (glass.fill, glass.ring(theme))
}

/// The plate under the column and the card: one surface of the floating tone that stands against the edge of the screen. On a light look its tone is the soft glass of a
/// surface of words (`design::soft_glass`: a solid grey the look's words still read on, and the hairline of the tab it rests as). It casts what a
/// floating box casts, as a box that runs on past the edge (the window ends there), and it is drawn as a path, because no glass can be cut to its shape (`rail::plate`).
fn plate_layer(theme: &Theme, parts: rail::plate::Parts, side: Side) -> gpui_kit::Div {
    let body = parts.body();
    let line = rail::plate::outline(body, side, parts.bell);
    let (fill, ring) = plate_tones(theme);
    let beyond = 40.0;
    let (x, w) = match side {
        Side::Left => (body.x - beyond, body.w + beyond),
        Side::Right => (body.x, body.w + beyond),
    };
    div()
        .absolute()
        .size_full()
        .child(
            div()
                .absolute()
                .left(px(x as f32))
                .top(px(body.y as f32))
                .w(px(w as f32))
                .h(px(body.h as f32))
                .shaped(crate::design::Form::Chip)
                .shadow(design::shadow(theme, Tone::Floating)),
        )
        .child(canvas(|_, _, _| {}, move |bounds, (), window, _| paint_plate(bounds, &line, fill, ring, window)).absolute().size_full())
}

/// Paints the outline of the plate: filled, and with the ring of what floats on the sides that face the screen (not along the edge, where the line
/// has no side to it: it is closed there by the fill alone).
fn paint_plate(bounds: Bounds<Pixels>, line: &[(f64, f64)], fill: Hsla, ring: Hsla, window: &mut Window) {
    let at = |(x, y): &(f64, f64)| gpui_kit::point(bounds.origin.x + px(*x as f32), bounds.origin.y + px(*y as f32));
    let trace = |path: &mut PathBuilder| {
        for (ix, point) in line.iter().enumerate() {
            if ix == 0 {
                path.move_to(at(point));
            } else {
                path.line_to(at(point));
            }
        }
    };
    let mut area = PathBuilder::fill();
    trace(&mut area);
    area.close();
    if let Ok(path) = area.build() {
        window.paint_path(path, fill);
    }
    let mut edge = PathBuilder::stroke(px(design::EDGE_WIDTH));
    trace(&mut edge);
    if let Ok(path) = edge.build() {
        window.paint_path(path, ring);
    }
}

// ---- the card ------------------------------------------------------------

pub struct CardView {
    state: Entity<RailState>,
    field: Entity<Field>,
    /// Where the keyboard is while the reply is not being typed: the keys
    /// that answer, and go from one agent to the next, are heard here.
    focus: FocusHandle,
    /// The agent the field was made ready for, and what its field is for on that card.
    prepared: Option<(Key, FieldFor)>,
    /// Whose reply the field holds now (`replies::field_target`): none while it is for an answer of the user's own, or while the card shows no field. What the field holds is
    /// read before it is changed (`turn_field`), and kept for this agent, so that a card that goes to another agent's, or shuts, takes nothing with it.
    field_of: Option<Target>,
    /// What the card asked when the words in its field were begun: none while the field is empty, and `Some(None)` where no question stood on the card. Words that were written for one
    /// question are not sent as the answer to another (`send`): the agent may have gone on to its next while they were being written.
    written_against: Option<Option<crate::menu::Menu>>,
    /// Whether the keyboard is in the card: a key opened it (`take_keyboard`) or one was pressed in it. The line of keys says `esc` only then.
    keyed: bool,
    /// The card that was drawn last, and how much of it showed: what a hand-over fades out when the card goes to another agent's (`rail::hand_over`). Kept only where cards are handed over.
    shown: Option<(Card, f32)>,
    /// The card that stood, and since when it goes, while the card of another agent comes in its place: what is drawn until it is gone, and how much of it showed when it began to go.
    hand: Option<Hand>,
    /// Whether a card that goes to another agent's is handed over: in a window that the system moves, and where motion is wanted. Elsewhere (a test) it takes the place of the other in one frame.
    hands_over: bool,
    _subscriptions: Vec<Subscription>,
}

/// A card on its way out for the card of another agent (`CardView::hand`).
struct Hand {
    card: Card,
    since: Instant,
    level: f32,
}

impl CardView {
    pub fn new(state: Entity<RailState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let theme = state.read(cx).theme;
        let field = cx.new(|cx| Field::new(tr!("Reply"), theme, SAID_SIZE, window, cx));
        let subscriptions = vec![
            cx.observe_in(&state, window, |this, _, window, cx| this.prepare(window, cx)),
            cx.subscribe(&field, |this, _, _: &FieldEvent, cx| {
                this.keep_reply(cx);
                cx.notify();
            }),
        ];
        let focus = cx.focus_handle();
        let mut this = CardView {
            state,
            field,
            focus,
            prepared: None,
            field_of: None,
            written_against: None,
            keyed: false,
            shown: None,
            hand: None,
            hands_over: false,
            _subscriptions: subscriptions,
        };
        this.prepare(window, cx);
        cx.defer_in(window, |this, window, cx| {
            let focus = this.focus.clone();
            window.focus(&focus, cx);
        });
        this
    }

    /// Readies the reply for the agent that is shown: what was typed for
    /// another is not for this one. A card that goes to another agent's is handed over first (`hand_over_to`): the reply is readied when the card that stood is gone.
    fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, card) = {
            let state = self.state.read(cx);
            (state.theme, state.card.clone())
        };
        let Some(card) = &card else {
            // The card shuts: what was typed in it is kept for its agent before the field is emptied, and is there when the card opens again.
            self.turn_field(None, window, cx);
            self.prepared = None;
            self.keyed = false;
            self.shown = None;
            self.hand = None;
            if self.typing(window, cx) {
                window.focus(&self.focus, cx);
            }
            cx.notify();
            return;
        };
        if !card_can_reply(card) && self.typing(window, cx) {
            window.focus(&self.focus, cx);
        }
        self.hand_over_to(&card.agent.key);
        if !self.leaving() {
            self.ready_for(card, theme, window, cx);
        }
        cx.notify();
    }

    /// Readies the reply for the agent of `card`: what was typed for another is not for this one, and what was typed for this one is back.
    fn ready_for(&mut self, card: &Card, theme: Theme, window: &mut Window, cx: &mut Context<Self>) {
        let key = card.agent.key.clone();
        // An agent that asks for words of the user's own (omp's `Other (type your own)`) is answered in the field; one that asks the person to choose is not, and the field says so.
        let used = field_for(card);
        let placeholder = match used {
            FieldFor::Own => tr!("Your own answer").to_string(),
            FieldFor::Choice => tr!("Choose an answer above").to_string(),
            FieldFor::Reply => tr_f!("Reply to {}", card.agent.title()),
        };
        self.turn_field(Some(card), window, cx);
        if self.prepared.as_ref() != Some(&(key.clone(), used)) {
            self.prepared = Some((key, used));
            self.field.update(cx, |field, cx| field.set_placeholder(placeholder, window, cx));
        }
        self.field.update(cx, |field, cx| field.set_theme(theme, cx));
    }

    /// The field is made ready for `card` (none: it shut). What it holds is read before it is changed and kept for the agent it was written for (`replies`); what was kept for the agent of
    /// `card` comes back with its caret; and where nothing was, the field is empty, as it was for every card before. The field of an answer of the user's own, and a card with no field, are
    /// nobody's reply: the words in them are let go of, and never kept. A card that is only drawn again (the answer was refreshed, the Thread came to name its session) takes nothing out of it.
    fn turn_field(&mut self, card: Option<&Card>, window: &mut Window, cx: &mut Context<Self>) {
        let to = card.and_then(replies::field_target);
        let now = card.map(|card| (card.agent.key.clone(), field_for(card)));
        if self.prepared == now {
            match (&self.field_of, &to) {
                (None, None) => return,
                (Some(was), Some(is)) if was.same_thread(is) => {
                    self.field_of = to;
                    return;
                }
                _ => {}
            }
        }
        let held = self.field.read(cx);
        let reply = Reply::new(held.text(), held.caret(cx));
        let turn = replies::turn(self.field_of.as_ref().map(|target| (target, reply)), to.as_ref());
        // Whose the field is comes before what it holds changes: the change is heard as a change of the reply of `to`.
        self.field_of = to;
        match turn {
            Turn::Stay => {}
            Turn::Set(reply) => self.field.update(cx, |field, cx| field.restore(reply.text(), reply.caret(), window, cx)),
            Turn::Clear => self.field.update(cx, |field, cx| field.clear(window, cx)),
        }
    }

    /// `Open in Thread` is pressed: the pane of the agent is brought in front, and what was written in the card goes with it, as a draft of that Thread (`offered`, `chat_ui::card_reply`). The reply is
    /// not sent and not emptied from here: it is the store's now, and the Thread says when it has it. The card lets go of it, so that the words are not kept a second time as the card shuts after
    /// the Thread has taken them. A card of an agent that has no Thread (a Terminal) hands nothing over, and keeps what was written.
    fn open_thread(&mut self, agent: &Agent, cx: &mut Context<Self>) {
        if agent.how.is_some() && self.field_of.is_some() {
            let held = self.field.read(cx);
            if offered::offer(agent, Reply::new(held.text(), held.caret(cx))) {
                self.field_of = None;
            }
        }
        emit(&self.state, RailEvent::Reveal(agent.key.clone()), cx);
    }

    /// What the field holds is kept for the agent it is for, at every change: a card that is let go of in a way that asks nothing of the field (its window shut under it) loses no word.
    /// It also notes the question that stood on the card when the words were begun (`written_against`), and lets go of it when the field is empty again.
    fn keep_reply(&mut self, cx: &App) {
        if let Some(target) = &self.field_of {
            let held = self.field.read(cx);
            replies::keep(target, Reply::new(held.text(), held.caret(cx)));
        }
        if self.field.read(cx).text().trim().is_empty() {
            self.written_against = None;
        } else if self.written_against.is_none() {
            self.written_against = Some(self.question_now(cx));
        }
    }

    /// What the card of the agent asks now, as it stands in the state.
    fn question_now(&self, cx: &App) -> Option<crate::menu::Menu> {
        self.state.read(cx).card.as_ref().and_then(|card| card.menu.clone())
    }

    /// The card of the agent with `key` is to be shown. Where cards are handed over (a window that the system moves, and motion wanted) the card that is drawn goes first and this one comes after,
    /// each over half of `Motion::FAST` (`rail::hand_over`); else it takes the other's place in the same frame. A hand-over that is going goes on, and one that has begun to come in is taken over from
    /// where it stands, so that a card that is half seen is not seen whole again for a moment to be seen going.
    fn hand_over_to(&mut self, key: &Key) {
        if !self.hands_over || !widgets::moves() {
            self.hand = None;
            return;
        }
        if !self.prepared.as_ref().is_some_and(|(was, _)| was != key) {
            return;
        }
        let now = widgets::now();
        let level = match self.hand.as_ref().map(|hand| hand_over::phase(now.saturating_duration_since(hand.since), hand.level)) {
            Some(Phase::Out(_)) => return,
            Some(Phase::In(opacity)) => opacity,
            Some(Phase::Done) | None => 1.0,
        };
        if let Some((card, _)) = self.shown.clone() {
            self.hand = Some(Hand { card, since: now, level });
        }
    }

    /// Whether the card that stood is still on its way out: the reply is not readied for the card that comes until it is gone.
    fn leaving(&self) -> bool {
        self.hand.as_ref().is_some_and(|hand| {
            matches!(hand_over::phase(widgets::now().saturating_duration_since(hand.since), hand.level), Phase::Out(_))
        })
    }

    /// The card to draw and how much of it shows. While a card is handed over to this one, the card that stood is drawn first, going, and then this one, coming; the reply is readied for it at the turn.
    fn handed(&mut self, card: Card, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> (Card, f32) {
        let Some(hand) = &self.hand else {
            return (card, 1.0);
        };
        match hand_over::phase(widgets::now().saturating_duration_since(hand.since), hand.level) {
            Phase::Out(opacity) => {
                let stood = hand.card.clone();
                window.request_animation_frame();
                (stood, opacity)
            }
            Phase::In(opacity) => {
                self.ready_at_the_turn(&card, theme, window, cx);
                window.request_animation_frame();
                (card, opacity)
            }
            Phase::Done => {
                self.hand = None;
                self.ready_at_the_turn(&card, theme, window, cx);
                (card, 1.0)
            }
        }
    }

    /// The reply is readied for `card` the first time it is drawn after the card that stood has gone.
    fn ready_at_the_turn(&mut self, card: &Card, theme: Theme, window: &mut Window, cx: &mut Context<Self>) {
        if self.prepared.as_ref().map(|(key, _)| key) != Some(&card.agent.key) {
            self.ready_for(card, theme, window, cx);
        }
    }

    /// Which agent's card was drawn last and how much of it showed, where cards are handed over: for a test to read.
    #[cfg(all(test, feature = "offscreen"))]
    fn drawn(&self) -> Option<(Key, f32)> {
        self.shown.as_ref().map(|(card, shows)| (card.agent.key.clone(), *shows))
    }

    /// Types in the reply, as the input method would.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// Files were let go on the agent's tile: their paths go into the reply as words, unsent (`rail::drop_text`), after what is in it already, and the
    /// keyboard goes there for the person to add theirs.
    pub fn drop_paths(&mut self, paths: &[std::path::PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.field.read(cx).text().to_string();
        let Some(words) = rail::drop_text(&typed, paths) else {
            return;
        };
        self.type_text(&words, window, cx);
        self.take_keyboard(true, window, cx);
    }

    /// Where the keyboard is while the reply is not being typed: the plate gives it here when a card opens.
    fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// Whether there are words in the reply field that would be lost if the card closed.
    pub fn has_reply(&self, cx: &App) -> bool {
        !self.field.read(cx).text().trim().is_empty()
    }

    /// Whether the reply is what the keyboard is in.
    fn typing(&self, window: &Window, cx: &App) -> bool {
        self.field.read(cx).focus.is_focused(window)
    }

    /// The keyboard goes to the card: to the reply when `typing`, else to the
    /// keys that answer. A panel that does not bring the app does not get it
    /// by itself, so the app is brought, and who had the keyboard is noted,
    /// for it to be given back when the card goes.
    pub fn take_keyboard(&mut self, typing: bool, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_os = "macos")]
        {
            // A test has no system window, and nothing to bring.
            if crate::macos::native(window).is_some() {
                crate::macos::remember_front();
                cx.activate(true);
                window.activate_window();
            }
        }
        let focus = if typing { self.field.read(cx).focus.clone() } else { self.focus.clone() };
        window.focus(&focus, cx);
        self.keyed = true;
        cx.notify();
    }

    /// What a key does on the card while the reply is not being typed: the
    /// number keys answer, `j` and `k` (or the arrows) go to the next agent
    /// and the one before, `e` marks what is over as seen, `r` is for typing a
    /// reply. Esc takes an answer back, and else puts the card away,
    /// wherever the keyboard is. This is heard before the reply is, or its
    /// field would take the keys for text.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = &keystroke.modifiers;
        let Some(card) = self.state.read(cx).card.clone() else {
            return;
        };
        // A key that is heard here is a key pressed with the keyboard in the card: the line of keys may say `esc` from now on.
        if !self.keyed {
            self.keyed = true;
            cx.notify();
        }
        let key = card.agent.key.clone();
        let said = keystroke.key.as_str();
        if said == "escape" {
            cx.stop_propagation();
            let event = if card.pending.is_some() { RailEvent::Undo } else { RailEvent::Close };
            emit(&self.state, event, cx);
            return;
        }
        let plain = !modifiers.platform && !modifiers.control && !modifiers.alt && !modifiers.function;
        if !plain || self.typing(window, cx) {
            return;
        }
        let can_clear = card_can_clear(&card);
        let can_reply = card_can_reply(&card);
        let has_text = !self.field.read(cx).text().trim().is_empty();
        let can_reveal = card_enter_reveals(&key, has_text);
        let has_details = rail::blocks_of(&card, rail::limits_told(&card.agent)).iter().any(|block| matches!(block, Block::Details(..)));
        let event = if let Some(choice) = card.menu.as_ref().and_then(|menu| rail::choice_of(menu, said)) {
            Some(RailEvent::Answer(key, choice))
        } else {
            match said {
                "j" | "down" => Some(RailEvent::Step(1)),
                "k" | "up" => Some(RailEvent::Step(-1)),
                "e" if can_clear => Some(RailEvent::Clear(key)),
                // A reply that was written is sent by the key that sends it; Schedules has no reply field.
                "enter" if can_reveal => Some(RailEvent::Reveal(key)),
                "r" if can_reply => {
                    cx.stop_propagation();
                    self.take_keyboard(true, window, cx);
                    return;
                }
                // The details open and shut under the key that their row says.
                "d" if has_details => {
                    cx.stop_propagation();
                    details::toggle(&self.state, &key, cx);
                    return;
                }
                _ => None,
            }
        };
        if let Some(event) = event {
            cx.stop_propagation();
            emit(&self.state, event, cx);
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.state.read(cx).card.as_ref().map(|card| card.agent.key.clone()) else {
            return;
        };
        let text = self.field.read(cx).text().trim().to_string();
        if text.is_empty() {
            return;
        }
        // The agent went on to another question while the words were being written: they are for the one that stood then, and are not sent as the answer to this. They stay in the
        // field, and the card shows what it asks now; the next press sends them to it, as the person has seen it.
        let now = self.question_now(cx);
        let stale = self.written_against.as_ref().is_some_and(|then| !same_question(then.as_ref(), now.as_ref()));
        if stale {
            self.written_against = Some(now);
            cx.notify();
            return;
        }
        self.field.update(cx, |field, cx| field.clear(window, cx));
        emit(&self.state, RailEvent::Reply(key, text), cx);
    }

    /// Words that were sent from the card of the agent at `key` and were not taken (the Thread does not take words at a choice, the ask was answered a moment before, the pane is gone) come
    /// back, so that what was written is not lost with a send that did not go. They are in the field again with the caret at their end when the card is still that agent's; words that were
    /// written since stay after them. Where the card has gone on to another agent, they are kept for the one they were written for (`replies`), and are there when its card is open again.
    pub fn put_back(&mut self, key: &Key, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (here, agent) = {
            let state = self.state.read(cx);
            (state.card.as_ref().is_some_and(|card| &card.agent.key == key), state.agents.iter().find(|agent| &agent.key == key).cloned())
        };
        if here {
            let held = self.field.read(cx).text().trim().to_string();
            let words = if held.is_empty() { text.to_string() } else { format!("{text} {held}") };
            self.field.update(cx, |field, cx| field.restore(&words, text.len(), window, cx));
            self.keep_reply(cx);
            return;
        }
        let Some(target) = agent.as_ref().and_then(replies::target_of) else {
            return;
        };
        let words = match replies::with(|drafts| drafts.recall(&target)) {
            Some(kept) if !kept.text().trim().is_empty() => format!("{text} {}", kept.text().trim()),
            _ => text.to_string(),
        };
        replies::keep(&target, Reply::new(words, text.len()));
    }
}

/// The one label of the card, over the stack of asks: `anatomy::label`, the quiet 11 points in the faint ink on a line of 14 (`rail::LABEL`), the same as every other card's
/// label (`build_rail_card_inside_one_look`, his A992a: it was a second style, 11 points semibold on a line of 16, beside the plain words of the rows).
fn label(text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
    anatomy::label(&theme, text)
}

/// A word of the card that is a button, in the calm way's recipe for one (`widgets::Kind::Quiet`): nothing round it at rest, the wash of the
/// design when it is pointed at and the deeper one when it is pressed. The picture before the word is part of the word.
fn action(id: &'static str, icon: &'static str, text: &'static str, theme: Theme) -> Stateful<gpui_kit::Div> {
    button(id, icon, text, theme, None, (design::wash(&theme), design::press(&theme)), theme.text)
}

/// The main action of a row of the card that has two: the one thing to do, a tone with its words on it and no line round it
/// (`widgets::Kind::Secondary`), and the last of the row, as the main one is the last of every foot.
fn main_action(id: &'static str, icon: &'static str, text: &'static str, theme: Theme) -> Stateful<gpui_kit::Div> {
    let quiet = design::quiet(&theme);
    button(id, icon, text, theme, Some(quiet.fill), (quiet.hover, quiet.pressed), quiet.ink)
}

/// The one button of the card's feet: `fill` is what it stands in at rest (none for a word), `lit` and `pressed` what it is when it is pointed at and when it is down, and `ink` its words. The wash
/// comes and goes over the time that every other wash of the window does (`controls::fade_hover_with_press`), and where motion is not wanted it is there at once, as it always was.
fn button(id: &'static str, icon: &'static str, text: &'static str, theme: Theme, fill: Option<Hsla>, (lit, pressed): (Hsla, Hsla), ink: Hsla) -> Stateful<gpui_kit::Div> {
    let button = div()
        .id(id)
        .h(px(FOOTER as f32))
        .px(px(11.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.0))
        .shaped(crate::design::Form::Control)
        .cursor_pointer()
        .when_some(fill, |button, fill| button.bg(fill))
        .active(move |style| style.bg(pressed))
        .text_size(px(12.0))
        .font_weight(crate::theme::medium())
        .text_color(ink);
    crate::controls::fade_hover_with_press(button, lit, move |button| button.hover(move |style| style.bg(lit)))
        .child(glyph(icon, crate::controls::ICON, theme.text))
        .child(text)
}

/// The frame of the card: what fills its window but for the margins, with the padding and the gap of the anatomy of the cards (`INSET` and
/// `SECTION` are its `PAD` and `GAP`). It has no surface of its own: the card is a part of the plate (`rail::plate`), which is the floating
/// tone, the corner and the ring that every card has, and what it casts.
fn frame(theme: &Theme) -> gpui_kit::Div {
    div().relative().size_full().overflow_hidden().flex().flex_col().gap(px(SECTION as f32)).p(px(INSET as f32)).text_color(theme.text)
}

/// The bubble of a tip is a tray of the anatomy of the cards, which is smaller than a card and has the corner of a block that stands on a surface
/// (`Form::Card`): the floating tone with what it casts, which stays inside its window's margin, and the ring that every card has, said after
/// the tone so that it does not replace the shadow. The tone is the one of the plate it comes from (`plate_layer`).
fn tray(theme: &Theme) -> gpui_kit::Div {
    div().shaped(crate::design::Form::Card).floating_over_apps(theme)
}

/// The note on a card that says why Cursio does not know how the agent is, and
/// when a click puts that right, the button for it.
fn silence_note(silence: Silence, key: &Key, theme: Theme, pill: &Entity<RailState>) -> gpui_kit::Div {
    let which = silence.agent().title();
    let (line, hint) = match silence {
        Silence::SetUp(agent) => (
            tr_f!("Cursio can\u{2019}t see how {which} is", which = which),
            if agent.tells_when_it_asks() {
                tr!("Set it up, and it says when it works, asks or is done").to_string()
            } else {
                // Nothing it can run says that it asks: that stays a guess from its screen.
                tr!("Set it up, and it says when it works or is done").to_string()
            },
        ),
        Silence::Restart(_) => (
            tr_f!("{which} is set up, but this one began before", which = which),
            tr!("Start it again, and it says how it is, and shows its subagents").to_string(),
        ),
    };
    let button = matches!(silence, Silence::SetUp(_)).then(|| {
        let (pill, key) = (pill.clone(), key.clone());
        let primary = design::primary(&theme);
        div()
            .id("rail-set-up")
            .h(px(26.0))
            .px(px(12.0))
            .flex_none()
            .flex()
            .items_center()
            .shaped(crate::design::Form::Chip)
            .bg(primary.fill)
            .text_size(px(12.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(primary.ink)
            .cursor_pointer()
            .map(|chip| crate::controls::fade_fill_with_press(chip, primary.hover))
            .active(move |style| style.bg(primary.pressed))
            .child(tr!("Set up"))
            .on_click(move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::SetUp(key.clone()), cx))
    });
    div()
        .h(px(rail::SILENCE as f32))
        .flex_none()
        .px(px(12.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .shaped(crate::design::Form::Card)
        .tone(&theme, Tone::Sunken)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.0))
                        .line_height(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(SharedString::from(line)),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .line_height(px(15.0))
                        .text_color(theme.text_dim)
                        .line_clamp(2)
                        .child(SharedString::from(hint)),
                ),
        )
        .children(button)
}

/// What the card shows of the agent's limits (`5h` and `7d`), with a bar for each, a dot where it is going faster than
/// its time, and when it resets. What the session cost is not here: it was a black chip in this strip, and it is the last fact of the line
/// under the head (`chips::line`).
fn limits_block(said: Option<&crate::limits::Said>, theme: Theme) -> gpui_kit::Div {
    // Limits that were read a while ago are said in quieter colours (a figure that may have moved), and not in a dimmer card.
    let stale = said.is_some_and(|s| s.old.is_some());
    let track = design::fill(&theme, Tone::Sunken);
    let gauge = |label: &'static str, part: &crate::limits::Part| {
        let color = limit_tone(part, &theme);
        let color = if stale { crate::theme::mix(color, track, 0.45) } else { color };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(5.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .text_size(px(11.0))
                    .line_height(px(14.0))
                    .child(div().font_weight(crate::theme::medium()).text_color(theme.text_dim).child(label))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if stale { theme.text_dim } else { theme.text })
                            .child(SharedString::from(if crate::limits::showing_left() {
                                tr_f!("{percent}% left", percent = part.shown_percent())
                            } else {
                                format!("{}%", part.percent)
                            })),
                    )
                    .when(part.pace == crate::limits::Pace::Over, |this| {
                        this.child(div().flex_none().size(px(5.0)).shaped(crate::design::Form::Round).bg(theme.warn))
                    })
                    .child(div().flex_1())
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.0))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(part.at.clone())),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(5.0))
                    .shaped(crate::design::Form::Round)
                    .bg(track)
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(relative(part.shown_fill().clamp(0.0, 1.0)))
                            .shaped(crate::design::Form::Round)
                            .bg(color),
                    ),
            )
    };
    // A strip with nothing round it: the bars are what is drawn, and the card is the one surface.
    div()
        .h(px(rail::LIMITS as f32))
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(14.0))
        .children(said.and_then(|s| s.five.as_ref()).map(|part| gauge("5h", part)))
        .children(said.and_then(|s| s.week.as_ref()).map(|part| gauge("7d", part)))
        .children(said.and_then(|s| s.month.as_ref()).map(|part| gauge("30d", part)))
}

/// The small pointer tab on the side of the card that faces the rail, level with the tile the card opened from.
fn card_beak(side: Side, theme: Theme) -> gpui_kit::Div {
    let beak = div()
        .absolute()
        .top(relative(0.5))
        .mt(px(-8.0))
        .w(px(6.0))
        .h(px(16.0))
        .shaped(crate::design::Form::Round)
        .bg(design::soft_glass::soft_glass_for_words(&theme).fill);
    match side {
        Side::Left => beak.left(px(PAD as f32 - 3.0)),
        Side::Right => beak.right(px(PAD as f32 - 3.0)),
    }
}

/// The size of the words of the card (what the agent said, what it was asked, its question, the answers it offers and the reply that is written): the Thread's
/// `THREAD_META`, the 12.5 of the type table that the tool rows of the Thread are set in, so it is the table's number and not one of the card's own. The line it stands on is
/// `rail::LINE` (18), the card's own count (the Thread's `TOOL_LINE` is 22 for a page, which is too tall for a card of 368 points).
const SAID_SIZE: f32 = crate::chat_ui::THREAD_META;

/// What the agent said: prose in the card's own voice, as many lines as `rail::lines_of` counted (a line more would be
/// cut off at the bottom of the card). It has a thin bar of the colour of how it stands at its side only where `bar` says: the card that waits for the person
/// (the bar is what says "this is what it needs"); in a card that is done, at work or has failed, the head's dot and word have said it already.
fn prose(text: String, theme: Theme, tone: Hsla, bar: bool) -> gpui_kit::Div {
    // The cut is made here, by the count the card's height was made with, so that the box has nothing left to cut and its own ellipsis never
    // follows the one a cut line carries (`rail::one_mark`).
    let text = rail::one_mark(&text, rail::SAID_LINES);
    let lines = rail::lines_of(&text, rail::SAID_LINES);
    div()
        .w_full()
        .h(px(LINE as f32 * lines as f32))
        .flex_none()
        .flex()
        .gap(px(design::SM))
        .when(bar, |this| {
            this.child(crate::probe::named(div().w(px(2.0)).h_full().flex_none().shaped(crate::design::Form::Round).bg(tone), || "rail-card-bar".into()))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(SAID_SIZE))
                .line_height(px(LINE as f32))
                .text_color(theme.text)
                .line_clamp(lines)
                .text_ellipsis()
                .child(SharedString::from(text)),
        )
}

/// What the agent was asked to do, as the person's line of the exchange: a faint `You` before the words, which are in the quiet ink and in the type of
/// the answer under them (it was a bold title, `Asked`, over a line of its own).
fn asked(text: String, theme: Theme) -> gpui_kit::Div {
    let lines = rail::lines_of(&text, rail::TASK_LINES);
    div()
        .w_full()
        .h(px(LINE as f32 * lines as f32))
        .flex_none()
        .flex()
        .gap(px(design::SM))
        // The person's line is QUOTED, as a Thread sets what the other side said: a quiet bar at its side, the whole height of the words. (The bar of what the
        // agent asks, `prose`, is the colour of how it stands and only where the card waits for the person; this one is the same grey in every card.)
        .child(crate::probe::named(div().w(px(2.0)).h_full().flex_none().shaped(crate::design::Form::Round).bg(quote_bar(&theme)), || "rail-card-quote".into()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .gap(px(design::SM))
                .text_size(px(SAID_SIZE))
                .line_height(px(LINE as f32))
                .child(div().flex_none().text_color(theme.text_faint).child(tr!("You")))
                .child(div().flex_1().min_w_0().text_color(theme.text_dim).line_clamp(lines).text_ellipsis().child(SharedString::from(text))),
        )
}

/// The colour of the bar that quotes the person's line: the faint ink of the card, taken solid into its tone, so that it reads as a rule and not as a word.
fn quote_bar(theme: &Theme) -> Hsla {
    crate::theme::mix(design::fill(theme, Tone::Floating), theme.text_faint, 0.6)
}

/// The question the agent asks, over its answers: in the type of the rest of the words (it was semibold, louder than what the agent said), for the answers
/// under it are what is pressed.
fn question_of(text: String, theme: Theme) -> gpui_kit::Div {
    let lines = rail::lines_of(&text, rail::QUESTION_LINES);
    div()
        .w_full()
        .h(px(LINE as f32 * lines as f32))
        .flex_none()
        .text_size(px(SAID_SIZE))
        .line_height(px(LINE as f32))
        .text_color(theme.text)
        .line_clamp(lines)
        .text_ellipsis()
        .child(SharedString::from(text))
}

/// Whether what a card asked then and what it asks now is the same question (`same_ask`): none is the same as none, and a question that has come where none stood is another.
fn same_question(then: Option<&crate::menu::Menu>, now: Option<&crate::menu::Menu>) -> bool {
    match then {
        Some(then) => same_ask(then, now),
        None => now.is_none(),
    }
}

/// Whether the question that stands on the card now is the one that was drawn when an answer was pressed: the same words and the same answers, in the same order. A box of a list
/// that ticks things (`menu::tick`) that was ticked since is the same answer, and where the cursor stands is no part of the question.
fn same_ask(drawn: &crate::menu::Menu, now: Option<&crate::menu::Menu>) -> bool {
    let words = |label: &String| crate::menu::tick(label).map_or(label.as_str(), |(_, rest)| rest).to_string();
    now.is_some_and(|now| {
        drawn.question == now.question
            && drawn.options.len() == now.options.len()
            && drawn.options.iter().zip(&now.options).all(|(one, other)| words(one) == words(other))
    })
}

/// The answers the agent offers, a row for each. What is being held for this agent is shown made, and the others step
/// back.
fn options_view(menu: &crate::menu::Menu, card: &Card, tone: Hsla, pill: &Entity<RailState>, theme: Theme) -> gpui_kit::Div {
    let key = card.agent.key.clone();
    let held_here = card.pending.as_ref().filter(|held| held.key == key).map(|held| held.option);
    let answers = keycaps::caps_of(card, false).answers;
    let options = menu.options.iter().enumerate().map(|(ix, option)| {
        let cursor = menu.cursor == Some(ix);
        // A row that ticks something shows a box, ticked or not, and says what it is for.
        let (ticked, option) = match crate::menu::tick(option) {
            Some((on, rest)) => (Some(on), rest.to_string()),
            None => (None, option.clone()),
        };
        let chosen = held_here == Some(ix);
        let stepped_back = held_here.is_some() && !chosen;
        let (quiet, primary) = (design::quiet(&theme), design::primary(&theme));
        let pill = pill.clone();
        let key = key.clone();
        let drawn = menu.clone();
        crate::probe::named(
            div()
                .id(("option", ix))
                .h(px(OPTION as f32))
                // The row is as tall as the field (`rail::OPTION`) and its words begin where the field's begin (`MD` in); a gap of the card (`anatomy::GAP`) between the cap and the words.
                .px(px(design::MD))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(anatomy::GAP))
                .shaped(crate::design::Form::Control)
                // What is held to be sent is the one thing done here: the primary. The row the keys are on is the one lit a step.
                .bg(if chosen { primary.fill } else if cursor { quiet.hover } else { quiet.fill })
                .cursor_pointer()
                .when(!chosen, |this| crate::controls::fade_fill_with_press(this, quiet.hover).active(move |style| style.bg(quiet.pressed)))
                .on_click(move |_: &ClickEvent, _, cx| {
                    // A press is an answer to the question that was drawn. Where the card holds another one now (the agent asked again, or went on to its next) the press is let go of and
                    // the card is drawn as it stands (`same_ask`): an answer is never given to a question that its giver did not see.
                    let now = pill.read(cx).card.as_ref().filter(|card| card.agent.key == key).and_then(|card| card.menu.clone());
                    if same_ask(&drawn, now.as_ref()) {
                        emit(&pill, RailEvent::Answer(key.clone(), ix), cx);
                    } else {
                        pill.update(cx, |_, cx| cx.notify());
                    }
                })
                // The key of the answer is a cap, as it is in the Thread's ask card: on the row's own ground, and on the primary's where the answer is held.
                .child(match keycaps::answer_key(answers, ix) {
                    Some(text) => {
                        let (ink, fill) = if chosen {
                            (primary.ink, crate::theme::mix(primary.fill, primary.ink, keycaps::CAP_SHARE + 0.06))
                        } else {
                            (theme.text_faint, keycaps::cap_ground(if cursor { quiet.hover } else { quiet.fill }, &theme))
                        };
                        crate::controls::key_cap_over(text, ink, fill).into_any_element()
                    }
                    None => div().w(px(crate::controls::CAP)).flex_none().into_any_element(),
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(SAID_SIZE))
                        .text_color(if chosen {
                            primary.ink
                        } else if stepped_back {
                            theme.text_faint
                        } else {
                            theme.text
                        })
                        .child(SharedString::from(option)),
                )
                .children(ticked.map(|on| {
                    div()
                        .size(px(16.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .shaped(crate::design::Form::Chip)
                        .bg(if on { tone } else { design::selected(&theme, Tone::Floating) })
                        .when(on, |this| this.child(glyph(assets::CHECK, crate::controls::ICON_SMALL, white())))
                })),
            move || format!("rail-ask-{}", ix + 1),
        )
    });
    div().flex_none().flex().flex_col().gap(px(OPTION_GAP as f32)).children(options)
}

/// The last lines of a screen, for a program that says nothing of its own.
fn screen_view(lines: &[String], mono: SharedString, theme: Theme) -> gpui_kit::Div {
    div()
        .w_full()
        .h(px((TAIL_PAD + TAIL_LINE * lines.len() as f64) as f32))
        .flex_none()
        .overflow_hidden()
        .flex()
        .flex_col()
        .justify_end()
        .px(px(10.0))
        .py(px((TAIL_PAD / 2.0) as f32))
        .shaped(crate::design::Form::Control)
        .tone(&theme, Tone::Sunken)
        .font_family(mono)
        .text_size(px(11.0))
        .line_height(px(TAIL_LINE as f32))
        .text_color(theme.text_dim)
        .children(
            lines.iter().map(|line| div().h(px(TAIL_LINE as f32)).flex_none().truncate().child(SharedString::from(line.clone()))),
        )
}

/// The head over the other asks that wait for the user: where this one stands among them (`2 of 5`), or how many wait besides it. In sentence case,
/// as the other heads of the card are; it was `WAITING FOR YOU` in capitals.
fn waiting_head(place: Option<(usize, usize)>, others: usize) -> String {
    match place {
        Some((nth, of)) => tr_f!("Needs you \u{b7} {nth} of {of}", nth = nth, of = of),
        None => tr_f!("Needs you \u{b7} {others}", others = others),
    }
}

/// The other asks that wait for the user, in the order of the queue: a line each, and a click opens its card. A row is the one height of a row of a list in a card
/// (`rail::STACK_ROW`, `anatomy::ROW`) and has the anatomy of a row of an agent: a mark's box with the dot of what is asked in it, the words in the 12 points of the card's second
/// size and in regular weight (the kind of ask was semibold, a second bold style), and, as every row that opens something has it, the chevron at the right end.
fn stack_view(stack: &rail::Stack, pill: &Entity<RailState>, theme: Theme) -> gpui_kit::Div {
    let shown = stack.others.len().min(rail::STACK_SHOWN);
    let left = stack.others.len() - shown;
    let title = waiting_head(stack.place, stack.others.len());
    let mut block = div().flex_none().flex().flex_col().child(label(title, theme).mb(px(rail::LABEL_GAP as f32)));
    for (ix, row) in stack.others.iter().take(shown).enumerate() {
        use crate::waiting::Kind as Asks;
        let dot = match row.kind {
            Asks::Permission => theme.warn,
            // accent: transient — the dot of a question or a plan that asks for you
            Asks::Question | Asks::Plan => theme.accent,
            Asks::SignIn => theme.text_faint,
        };
        let (pill, to) = (pill.clone(), row.key.clone());
        let line = div()
                .id(("queued", ix))
                .h(px(rail::STACK_ROW as f32))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(anatomy::GAP))
                .shaped(crate::design::Form::Chip)
                .cursor_pointer()
                .lit_shaped(&theme, Lit::Row)
                .on_click(move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Pick(to.clone()), cx))
                .child(
                    div()
                        .w(px(agent_row::MARK))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().size(px(agent_row::STATE_DOT)).flex_none().shaped(crate::design::Form::Round).bg(dot)),
                )
                .child(div().flex_none().text_size(px(anatomy::SUB)).text_color(theme.text).child(row.kind.word()))
                .child(
                    div()
                        .flex_none()
                        // What the name of who asks may take of the row; the title has the rest.
                        .max_w(px(120.0))
                        .truncate()
                        .text_size(px(anatomy::SUB))
                        .text_color(theme.text_dim)
                        .child(SharedString::from(row.who.clone())),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(anatomy::SUB))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(row.title.clone())),
                )
                .child(crate::probe::named(
                    chevron_place(glyph(assets::CHEVRON_RIGHT, crate::controls::ICON_SMALL, theme.text_faint)),
                    move || format!("rail-queued-chevron-{}", ix + 1),
                ));
        block = block.child(crate::probe::named(line, move || format!("rail-queued-{}", ix + 1)));
    }
    if left > 0 {
        block = block.child(
            div()
                .h(px(rail::STACK_ROW as f32))
                // Under the words of the rows above: the room that a mark and the gap after it take.
                .pl(px(agent_row::MARK + anatomy::GAP))
                .flex()
                .items_center()
                .text_size(px(anatomy::SUB))
                .text_color(theme.text_faint)
                .child(SharedString::from(tr_f!("+{left} more", left = left))),
        );
    }
    block
}

/// One block of the body, drawn from what `rail::blocks_of` said it is.
fn block_view(
    block: &Block,
    card: &Card,
    tone: Hsla,
    mono: &SharedString,
    pill: &Entity<RailState>,
    theme: Theme,
) -> AnyElement {
    let agent = &card.agent;
    match block {
        Block::Limits => limits_block(crate::limits::said_for(&agent.name).as_ref(), theme).into_any_element(),
        Block::Silence => match agent.silence {
            Some(silence) => silence_note(silence, &agent.key, theme, pill).into_any_element(),
            None => div().into_any_element(),
        },
        Block::Task(text) => asked(text.clone(), theme).into_any_element(),
        Block::Said(text) => {
            // What the slot's last reply says keeps the name it has always had for the scripts.
            let name = if *text == rail::reply_words(agent) { "rail-card-last-reply" } else { "rail-card-said" };
            // The bar is for the card that waits for the person.
            crate::probe::named(prose(text.clone(), theme, tone, agent.look == Look::Waiting), move || name.to_string()).into_any_element()
        }
        // What it does now or has done (`Thought`, `Reading rail.rs`), as a quiet row with the chevron of a row that opens, as the Thread's own thought has.
        Block::Activity(text) => crate::probe::named(
            opening_row(text.clone(), theme.text_dim, None, false, "rail-card-activity", theme),
            || "rail-card-activity".into(),
        )
        .into_any_element(),
        Block::Question(text) => question_of(text.clone(), theme).into_any_element(),
        Block::Options => match &card.menu {
            Some(menu) => options_view(menu, card, tone, pill, theme).into_any_element(),
            None => div().into_any_element(),
        },
        Block::Screen(lines) => {
            crate::probe::named(screen_view(lines, mono.clone(), theme), || "rail-card-screen".into()).into_any_element()
        }
        Block::Stack => stack_view(&card.stack, pill, theme).into_any_element(),
        Block::Kids => kids_view(agent, pill, theme).into_any_element(),
        // The model, what the session cost and what the turn did, behind the one row that opens them.
        Block::Details(rows, open) => details::view(rows, *open, &agent.key, pill, theme).into_any_element(),
        // The command an ask wants to run: the box of the screen's lines (mono 11, sunken), its lines already cut by `rail::command_lines` (the box
        // never wraps a line) and counted as the screen's box is (`Block::height`).
        Block::Command(lines) => {
            crate::probe::named(screen_view(lines, mono.clone(), theme), || "rail-card-command".into()).into_any_element()
        }
    }
}

/// The words of a row that opens something: 12 points in the regular weight, in `ink`, one line, an ellipsis where it is cut.
fn opening_words(text: impl Into<SharedString>, ink: Hsla) -> gpui_kit::Div {
    div().flex_1().min_w_0().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(ink).child(text.into())
}

/// The one place of the chevron that says a row opens: a box of `agent_row::BUTTON` across at the row's right end with the chevron in the middle of it, so that it stands where
/// the arrow of an `agent_row::action_button` stands in the rows of the open list (`build_rail_card_inside_one_look`: a chevron of 12 points ended the row, and an arrow of 24
/// ended another, two places for "this opens").
fn chevron_place(chevron: gpui_kit::Svg) -> gpui_kit::Div {
    div().flex_none().w(px(agent_row::BUTTON)).flex().items_center().justify_center().child(chevron)
}

/// A row of the card that opens something (`Thought`, `Explored 2 files`, `3 helpers done`): `ACTIVITY` high, its words from the start of the row and, at the
/// right end, the chevron that says it opens (turned down once it is open), in the one place of `chevron_place`. One function draws every such row, so that they are one look; its pieces are
/// named `{name}-words` and `{name}-chevron` for the scripts. A row that is a button gives `lit`, the ink its words take under the pointer, and its
/// chevron deepens with them: there is no box round such a row for the pointer to wash.
fn opening_row(words: impl Into<SharedString>, ink: Hsla, lit: Option<Hsla>, open: bool, name: &'static str, theme: Theme) -> gpui_kit::Div {
    let group = SharedString::from(format!("{name}-group"));
    let words = crate::probe::named(
        opening_words(words, ink).when_some(lit, |this, lit| this.group_hover(group.clone(), move |style| style.text_color(lit))),
        move || format!("{name}-words"),
    );
    let chevron = glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, crate::controls::ICON_SMALL, theme.text_faint)
        .when(lit.is_some(), |this| this.group_hover(group.clone(), move |style| style.text_color(theme.text_dim)));
    div()
        .group(group)
        .h(px(ACTIVITY as f32))
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(design::SM))
        .child(words)
        .child(crate::probe::named(chevron_place(chevron), move || format!("{name}-chevron")))
}

/// What stands under the agent: the helpers it told of (subagents) and the panes it began, as ONE row that says how many and how they stand (`3 helpers done`)
/// and is the toggle that opens the list; and, when it is open, a row for each that it lists (`rail::kin_listed`), hung under it, each the one anatomy of a row of an agent
/// (`agent_row::draw`, as the family card over the Thread's field draws a helper): the mark, the name, the state as a dot and a word in the word's own ink, and the arrow that
/// opens it at the row's end (`agent_row::action_button`, the one look of a row's buttons). A press on the row of a pane opens that pane's card. The arrow shows the pane in the
/// window; a subagent has no pane of its own, so its arrow shows the pane of its manager, where its helpers are told of (what the card's own Open does).
fn kids_view(agent: &Agent, pill: &Entity<RailState>, theme: Theme) -> gpui_kit::Div {
    let head = &agent.key;
    let kin = rail::kin_of(agent);
    let open = rail::is_expanded(head);
    let (shown, left) = rail::kin_listed(&kin);
    let asking = kin.iter().any(|one| one.look() == Look::Waiting);
    let toggle = {
        let (pill, head) = (pill.clone(), head.clone());
        let (ink, lit) = if asking { (theme.warn, theme.warn) } else { (theme.text_dim, theme.text) };
        crate::probe::named(
            opening_row(rail::kids_words(&kin), ink, Some(lit), open, "rail-kids-toggle", theme)
                .id("rail-kids-toggle")
                .cursor_pointer()
                .on_click(move |_: &ClickEvent, _, cx| {
                    rail::toggle_expanded(&head);
                    // The card is taller or shorter by it: the shell puts the windows in order again, as it does for a pin.
                    pill.update(cx, |_, cx| {
                        cx.emit(RailEvent::Step(0));
                        cx.notify();
                    });
                }),
            || "rail-kids-toggle".into(),
        )
    };
    // The room the words of a row have, as the family card counts it: the card's inside less the hang of the list, the mark, the two gaps, the arrow and the dot before the word.
    let inside = (CARD_WIDTH - 2.0 * (PAD + INSET)) as f32;
    let words_room = inside - agent_row::KID - agent_row::MARK - 2.0 * anatomy::GAP - agent_row::BUTTON - agent_row::DOT_ROOM;
    let rows = shown.into_iter().enumerate().map(|(ix, one)| {
        let n = ix + 1;
        // The pane that its arrow shows, and the pane that a press on the row opens (a subagent has none of the second).
        let (shows, opens) = match one {
            rail::Kin::Pane(pane) => (pane.key.clone(), Some(pane.key.clone())),
            rail::Kin::Helper(_) => (head.clone(), None),
        };
        // A pane that sleeps stands at the quiet dot and says `Asleep` in the quiet ink, and not at the green of what is done.
        let look = if matches!(one, rail::Kin::Pane(pane) if pane.sleeping().is_some()) { Look::Idle } else { one.look() };
        let word = match one {
            rail::Kin::Pane(pane) => worded(pane),
            rail::Kin::Helper(_) => SharedString::from(one.word()),
        };
        // How it stands is told by the dot and the word of the row, in the ink that reads as text (what is done is `ok`, what asks `warn`, what failed `danger`: `Status::word_colour`),
        // and so the mark carries no second dot, and a helper, which has no tile, an empty box that keeps the names of the list in one column.
        let mut row = agent_row::Row::standing(one.title().to_string(), look, false);
        row.word = Some(word.to_string());
        row.status = crate::mark::Status::of(look, look == Look::Done);
        row.dot = true;
        row.kid = true;
        let mark = match one {
            rail::Kin::Pane(pane) => rail_tile(pane, agent_row::MARK, None, theme, Duration::ZERO, false).into_any_element(),
            rail::Kin::Helper(_) => div().size(px(agent_row::MARK)).flex_none().into_any_element(),
        };
        let arrow = {
            let pill = pill.clone();
            crate::probe::named(
                agent_row::action_button(("kid-open", ix), agent_row::open_mark, tr!("Open in Cursio"), None, theme).on_click(move |_: &ClickEvent, _, cx| {
                    // The press is the arrow's, and not the row's as well: the row of a pane opens its card.
                    cx.stop_propagation();
                    emit(&pill, RailEvent::Reveal(shows.clone()), cx)
                }),
                move || format!("rail-kid-open-{n}"),
            )
        };
        let line = agent_row::draw(
            &row,
            words_room,
            theme,
            agent_row::Parts {
                mark,
                tail: None,
                actions: vec![arrow.into_any_element()],
                names: agent_row::Names { word: Some(format!("rail-kid-word-{n}")), ..Default::default() },
            },
        )
        .id(("kid", ix))
        .flex_none()
        .when_some(opens, |this, to| {
            let pill = pill.clone();
            this.cursor_pointer().lit_shaped(&theme, Lit::Row).on_click(move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Pick(to.clone()), cx))
        });
        crate::probe::named(line, move || format!("rail-kid-{n}"))
    });
    div()
        .flex_none()
        .flex()
        .flex_col()
        .child(toggle)
        .when(open, |this| this.children(rows))
        .when(open && left > 0, |this| {
            this.child(crate::probe::named(
                div()
                    .h(px(rail::KID_ROW as f32))
                    // Under the names of the rows above: the hang of the list, a mark's box and the gap after it.
                    .pl(px(agent_row::KID + agent_row::MARK + anatomy::GAP))
                    .flex()
                    .items_center()
                    .text_size(px(anatomy::SUB))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(tr_f!("+{left} more", left = left))),
                || "rail-kids-more".into(),
            ))
        })
}

/// The picture of `Seen` in a button of the foot: the check, in the ink it is given (`agent_row::action_button` asks its picture to draw itself so, as it does of `open_mark`).
fn check_mark(ink: Hsla) -> gpui_kit::Svg {
    glyph(assets::CHECK, crate::controls::ICON, ink)
}

/// What Escape does, at the left of the foot: its cap and the words of what it does, in the faint ink (`close` once a key was pressed in the card, `take it back` while an
/// answer is held, `dismiss` for one that was refused). It takes the room that the buttons leave. The cap stands on the card's own ground, as the cap of `Seen` does beside its
/// button, and the words are the quiet 11 points of the card's labels (`agent_row::PLACE_SIZE`).
fn esc_hint(words: &'static str, theme: Theme) -> gpui_kit::Div {
    crate::probe::named(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(design::XS))
            .text_size(px(agent_row::PLACE_SIZE))
            .text_color(theme.text_faint)
            .child(keycaps::cap(keycaps::ESC, design::fill(&theme, Tone::Floating), &theme))
            .child(tr!(words)),
        || "rail-card-esc".into(),
    )
}

/// What the field's send is made of: the colours of its fill, of its arrow, and of its fill under the pointer and pressed. They are the Thread's own two looks of its send
/// (`chat_ui::cards::send_colours`, which only the Thread's files can ask: the four colours are read from the same `Theme` fields here and `tests/send_disc.rs` holds them to
/// the numbers it has). At rest, with nothing written, it is the plate of the Thread's (6 per cent of the text's ink over the field) with the ink at 36 per cent for the arrow; lit, with words to send, it is the
/// text's ink with the ground of the pane for the arrow, and pointed at or pressed it goes away from the arrow, not towards it (`controls::deep_states`), so that the arrow reads
/// on every fill it has. The Thread's colours at rest are see-through tints that lie on its field; no ground of the rail lets what is behind the window through
/// (`tests/solid_rail.rs`), so here each of them is laid on the field's own ground (`theme::over`), which is what it looks like on in the Thread.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SendLook {
    fill: Hsla,
    arrow: Hsla,
    hover: Hsla,
    press: Hsla,
}

fn send_look(theme: &Theme, lit: bool) -> SendLook {
    let pane = crate::theme::to_hsla(theme.term.bg);
    if lit {
        let (hover, press) = crate::controls::deep_states(theme.text, pane);
        SendLook { fill: theme.text, arrow: pane, hover, press }
    } else {
        let field = theme.field_ground();
        let solid = |tint: Hsla| crate::theme::over(tint, field);
        // The hover and the press are the theme's own steps (`pill_hover`, `design::press`) laid on the field, not a colour made here for a hover.
        let plate = crate::theme::mix(field, theme.text, 0.06);
        let arrow = crate::theme::mix(plate, theme.text, 0.36);
        SendLook {
            fill: plate,
            arrow,
            hover: solid(theme.pill_hover),
            press: solid(design::press(theme)),
        }
    }
}

/// The send, a round disc of `controls::ICON_BUTTON` points in the field's own end with the arrow in it (it was a square of 28 with a corner of 6, filled towards the primary:
/// a second button beside the field's cap). It is the field's, so it has no ground of its own that is louder than the field when nothing is written. The caller gives the press.
fn send_disc(theme: Theme, lit: bool) -> Stateful<gpui_kit::Div> {
    let look = send_look(&theme, lit);
    div()
        .id("rail-send")
        .size(px(crate::controls::ICON_BUTTON))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .shaped(crate::design::Form::Round)
        .bg(look.fill)
        .map(|disc| crate::controls::fade_fill_with_press(disc, look.hover))
        .active(move |style| style.bg(look.press))
        .when(lit, |this| this.cursor_pointer())
        .child(glyph(assets::SEND, crate::controls::ICON, look.arrow))
}

/// The field the reply is written in, at the card's scale: the pocket of every field (`Surface::pocket`: the form fill and the form border) with the radius of a control.
/// An answer in flight is told in the same box in place of the reply, as tall, so that the card does not change its height for it.
fn capsule(theme: Theme) -> gpui_kit::Div {
    div().h(px(REPLY as f32)).flex_none().flex().items_center().shaped(crate::design::Form::Control).pocket(&theme, false)
}

impl CardView {
    /// The head of the card: who it is, how it stands, and what can be done with its place on the rail.
    fn header(&self, card: &Card, theme: Theme, cx: &mut Context<Self>) -> gpui_kit::Div {
        let agent = &card.agent;
        let key = agent.key.clone();
        let pill = self.state.clone();

        // At the right of the one line of the head: how it stands, as a dot and ONE word in the word's own ink and nothing round them (`head::state`, as `agent_row::draw`
        // says it). Where the agent needs the person the word is still `Needs you`, and why (`a permission`) is its tip, named for the scripts as it was (`rail-reason-*`).
        let state = head::state(agent, theme);

        let (pinned_now, muted_now) = (agent.is_pinned(), agent.is_muted());
        let pin = {
            let pinned = agent.is_pinned();
            let pill = pill.clone();
            let key = key.clone();
            crate::probe::named(
                div()
                    .id("rail-card-pin")
                    .size(px(crate::controls::ICON_BUTTON))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(crate::design::Form::Chip)
                    .when(pinned, |this| this.selected_tone(&theme, Tone::Floating))
                    .cursor_pointer()
                    .lit_shaped(&theme, Lit::IconButton)
                    .tooltip(widgets::tip(
                        if pinned { tr!("Unpin") } else { tr!("Pin") },
                        None,
                        None,
                        theme,
                    ))
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        pill.update(cx, |state, cx| {
                            state.toggle_pin(&key);
                            cx.emit(RailEvent::Step(0));
                            cx.notify();
                        });
                        cx.notify();
                    }))
                    .child(glyph(assets::PIN, crate::controls::ICON, if pinned { theme.text } else { theme.text_dim })),
                || "rail-card-pin".into(),
            )
        };
        let mute = {
            let muted = agent.is_muted();
            let pill = pill.clone();
            let key = key.clone();
            crate::probe::named(
                div()
                    .id("rail-card-mute")
                    .h(px(crate::controls::ICON_BUTTON))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(crate::design::Form::Chip)
                    .cursor_pointer()
                    .lit_shaped(&theme, Lit::Chip)
                    .tooltip(widgets::tip(
                        if muted { tr!("Unmute") } else { tr!("Mute") },
                        Some(tr!("It does not pull the rail open")),
                        None,
                        theme,
                    ))
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        pill.update(cx, |state, cx| {
                            state.toggle_mute(&key);
                            cx.emit(RailEvent::Step(0));
                            cx.notify();
                        });
                        cx.notify();
                    }))
                    // What is on is said in words: a bell that is not there says less than a word that is.
                    .map(|this| {
                        if muted {
                            this.px(px(design::SM))
                                .selected_tone(&theme, Tone::Floating)
                                .text_size(px(11.0))
                                .font_weight(crate::theme::medium())
                                .text_color(theme.warn)
                                .child(tr!("Muted"))
                        } else {
                            this.w(px(crate::controls::ICON_BUTTON)).child(glyph(BELL, crate::controls::ICON, theme.text_dim))
                        }
                    }),
                || "rail-card-mute".into(),
            )
        };
        // How the whole rail is ordered, in a word that is the toggle: `Priority` puts what needs the user first, `Order`
        // keeps the order of the panes. It stands in the head of every card, as the pin and the mute do.
        let sort = {
            let mode = rail::sort_mode();
            let pill = pill.clone();
            crate::probe::named(
                div()
                    .id("rail-sort-mode")
                    .h(px(crate::controls::ICON_BUTTON))
                    .px(px(design::SM))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(crate::design::Form::Chip)
                    .text_size(px(11.0))
                    .font_weight(crate::theme::medium())
                    .text_color(theme.text_dim)
                    .cursor_pointer()
                    .lit_shaped(&theme, Lit::Chip)
                    .tooltip(widgets::tip(tr!("Order of the rail"), Some(mode.about()), None, theme))
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        pill.update(cx, |state, cx| {
                            state.toggle_sort();
                            cx.emit(RailEvent::Step(0));
                            cx.notify();
                        });
                        cx.notify();
                    }))
                    .child(mode.word()),
                || "rail-sort-mode".into(),
            )
        };
        let dismiss = {
            let pill = pill.clone();
            crate::probe::named(
                div()
                    .id("rail-dismiss")
                    .size(px(crate::controls::ICON_BUTTON))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(crate::design::Form::Chip)
                    .cursor_pointer()
                    .lit_shaped(&theme, Lit::IconButton)
                    .tooltip(widgets::tip(
                        tr!("Put rail away"),
                        Some(tr!("Stays away until more agents need you")),
                        None,
                        theme,
                    ))
                    .on_click(move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Dismiss, cx))
                    .child(glyph(assets::MINUS, crate::controls::ICON, theme.text_dim)),
                || "rail-dismiss".into(),
            )
        };
        let close = crate::probe::named(
            crate::probe::named(
                round_button("rail-card-close", assets::CLOSE, theme, 24.0).on_click({
                    let pill = pill.clone();
                    move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Close, cx)
                }),
                || "rail-card-close".into(),
            ),
            || "rail-close".into(),
        );

        // What is done now and then (putting the rail away, the order, the pin, the mute) shows while the head is pointed at, or
        // when the pin or the mute is on: the card at rest has the name, how it stands, and the way out. A card that has the
        // pin or the mute on keeps the tools in the row; every other card lays them over the end of the head, in its own tone,
        // so that they take no room from the words until the pointer brings them (the name and where it is had room for a
        // place and the seconds before the tools were four, and lost it to buttons that were not there).
        let kept = pinned_now || muted_now;
        let tools = div().flex_none().flex().items_center().gap(px(2.0)).child(dismiss).child(sort).child(pin).child(mute);
        let (in_row, over_row) = if kept { (Some(tools), None) } else { (None, Some(tools)) };
        // The head is ONE line: the mark with no tile under it, the name at the size of a row and semibold, how it stands at the right, and the way out.
        let line = div()
            .group("rail-card-head")
            .relative()
            .h(px(rail::HEAD_ROW as f32))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(crate::probe::named(bare_mark(agent, theme), || "rail-card-mark".into()))
            .child(crate::probe::named(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(anatomy::SUB))
                    .line_height(px(anatomy::SUB_LINE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(SharedString::from(agent.title().to_string())),
                || "rail-card-title".into(),
            ))
            .child(crate::probe::named(state, || "rail-card-state".into()))
            .child(div().flex_none().flex().items_center().gap(px(2.0)).children(in_row).child(close))
            .children(over_row.map(|tools| {
                // The tone of the card, and a short fade at the start of the piece, as the buttons of a session row have: the end of
                // the words goes into the tone and is not cut off by the first button.
                let card = design::soft_glass::soft_glass_for_words(&theme).fill;
                let veil = gpui_kit::linear_gradient(
                    90.0,
                    gpui_kit::linear_color_stop(design::fade(card, 0.0), 0.0),
                    gpui_kit::linear_color_stop(card, 1.0),
                );
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    // The width of the close button and the gap before it (the 2 that the head's tools are apart).
                    .right(px(crate::controls::ICON_BUTTON + 2.0))
                    .flex()
                    .items_center()
                    .invisible()
                    .group_hover("rail-card-head", |style| style.visible())
                    .child(div().flex_none().w(px(design::SM)).h_full().bg(veil))
                    .child(div().flex_none().h_full().flex().items_center().bg(card).child(tools))
            }));
        // Under it ONE line of the place: where it is and for how long, in the quiet ink with a dot between them (`chips::plan` says which of them stand in the card's inside). What its
        // Thread runs on and what the session cost are not here: they stand behind the row of the details. The head ends in the quiet rule, which is counted with it (`rail::head_height`).
        let inside = (CARD_WIDTH - 2.0 * (PAD + INSET)) as f32;
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(rail::HEAD_GAP as f32))
            .child(line)
            .children(rail::place_line(agent).map(|facts| chips::line(&chips::plan(&facts, inside), theme)))
            .child(head::rule(&theme).mt(px((rail::RULE_GAP - rail::HEAD_GAP) as f32)))
    }

    /// What is under the body. An agent has a capsule to write its answer in, with what belongs to it inside (to open
    /// its pane, to stop it, to mark what it did as seen, to send), and the keys under it in a line of their own. One
    /// that has no pane has a row of buttons instead.
    fn composer(&self, card: &Card, tone: Hsla, theme: Theme, has_text: bool, typing: bool, cx: &mut Context<Self>) -> gpui_kit::Div {
        let agent = &card.agent;
        let key = agent.key.clone();
        let pill = self.state.clone();
        let row = || div().h(px(FOOTER as f32)).w_full().flex_none().flex().items_center().gap(px(anatomy::GAP));

        // An agent outside Cursio has no pane: there is nothing to open, to stop or to answer. It can be gone back to in
        // a tab here, when it said which session it is in, and sent away.
        if let Some(outside) = &agent.outside {
            // The card's foot, at its right: what puts it away, then the one thing to do, last.
            return row()
                .justify_end()
                .child(
                    crate::probe::named(action("rail-forget", assets::CHECK, tr!("Dismiss"), theme), || "rail-forget".into()).on_click({
                        let (pill, key) = (pill.clone(), key.clone());
                        move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Forget(key.clone()), cx)
                    }),
                )
                .when(outside.resume.is_some(), |this| {
                    this.child(
                        crate::probe::named(main_action("rail-continue", assets::OPEN, tr!("Continue here"), theme), || "rail-continue".into())
                            .on_click({
                                let (pill, key) = (pill.clone(), key.clone());
                                move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Continue(key.clone()), cx)
                            }),
                    )
                });
        }
        // The entry of a computer that cannot be reached has no pane either: it can be asked again, and the computer
        // can be opened (which says why in its own words, and tries to connect).
        if agent.gone.is_some() {
            return row()
                .justify_end()
                .child(
                    crate::probe::named(action("rail-open", assets::OPEN, tr!("Open computer"), theme), || "rail-open".into()).on_click({
                        let (pill, key) = (pill.clone(), key.clone());
                        move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Reveal(key.clone()), cx)
                    }),
                )
                .child(
                    crate::probe::named(main_action("rail-retry", assets::OPEN, tr!("Try again"), theme), || "rail-retry".into()).on_click({
                        let (pill, key) = (pill.clone(), key.clone());
                        move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Retry(key.clone()), cx)
                    }),
                );
        }

        let tools = rail::tools_of(agent);
        let caps = keycaps::caps_of(card, self.keyed);
        // The button that shows the pane says what it shows, in words: `Open Thread` for a Thread that says what it runs on, and `Open` for a pane that does not, with the arrow out of a box before them
        // (`open_button`), and its tip says where (`Open in Thread`, `Open in Cursio`). It has a second name for scripts, `rail-open-thread`. It is the one way from the card to the agent
        // where the card cannot answer it (an answer that is long, a failure, a question that has no choice to click here), and so it is a word and not a picture.
        let open = {
            let open = crate::probe::named(open_button::open_button(agent, theme), || "rail-open".into());
            let open = if agent.how.is_some() { crate::probe::named(open, || "rail-open-thread".into()) } else { open };
            let agent = agent.clone();
            open.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_thread(&agent, cx)))
        };
        let inside = match &card.pending {
            // An answer said to another computer is on its way, and cannot be taken back: it says so, and when it did
            // not get there it says why, with a way to put the words away.
            Some(held) if !held.is_held() => {
                let failed = matches!(held.stage, rail::Stage::Failed(_) | rail::Stage::Kept(_));
                let kept = matches!(held.stage, rail::Stage::Kept(_));
                capsule(theme)
                    .w_full()
                    .gap(px(anatomy::GAP))
                    // The ends of the line stand where the field's own words and its send stand: the words `MD` in, a button `XS` in.
                    .pl(px(if failed { design::XS } else { design::MD }))
                    .pr(px(design::MD))
                    .when(failed, |this| {
                        // A kept answer is taken back (it is not sent when the computer answers); a note of one that was
                        // refused is put away.
                        let (icon, words) = if kept { (assets::UNDO, tr!("Take it back")) } else { (assets::CHECK, tr!("Dismiss")) };
                        this.child(action("rail-undo", icon, words, theme).on_click({
                            let pill = pill.clone();
                            move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Undo, cx)
                        }))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .max_h(px(rail::HELD_LINES as f32 * rail::LABEL as f32))
                            .line_clamp(rail::HELD_LINES)
                            // The card's label: 11 points on a line of `rail::LABEL`.
                            .text_size(px(agent_row::PLACE_SIZE))
                            .line_height(px(rail::LABEL as f32))
                            .text_color(if failed { theme.warn } else { theme.text_dim })
                            .child(SharedString::from(held.words(held.key == key))),
                    )
            }
            // An answer is on its way, and can be taken back until it goes.
            Some(held) => capsule(theme)
                .w_full()
                .gap(px(anatomy::GAP))
                .pl(px(design::XS))
                .pr(px(design::MD))
                .child(action("rail-undo", assets::UNDO, tr!("Take it back"), theme).on_click({
                    let pill = pill.clone();
                    move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Undo, cx)
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(design::XS))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(agent_row::PLACE_SIZE))
                                .line_height(px(rail::LABEL as f32))
                                .text_color(theme.text_dim)
                                .child(SharedString::from(held.words(held.key == key))),
                        )
                        .child(
                            div().w_full().h(px(3.0)).shaped(crate::design::Form::Round).bg(design::selected(&theme, Tone::Sunken)).child(
                                div().h_full().shaped(crate::design::Form::Round).bg(tone).with_animation(
                                    ("hold", held.serial),
                                    Animation::new(Duration::from_secs_f32(held.hold.max(0.1))),
                                    |bar, delta| bar.w(relative(1.0 - delta)),
                                ),
                            ),
                        ),
                ),
            // The reply: the Thread's field at the card's scale, with the send as the ONE thing inside it and, while it is empty and the keyboard is elsewhere, the cap
            // of the key that brings the cursor to it. The buttons that are words stand in the foot under it.
            None => {
                let send = crate::probe::named(
                    send_disc(theme, has_text).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.send(window, cx))),
                    || "rail-send".into(),
                );
                let field = crate::probe::named(
                    capsule(theme)
                        .flex_1()
                        .min_w_0()
                        .gap(px(design::XS))
                        // The disc is as far from the field's end as from its top and bottom (`REPLY` less the disc, halved), so that it sits in the round of the corner.
                        .pr(px((REPLY as f32 - crate::controls::ICON_BUTTON) / 2.0))
                        .child(
                            div()
                                .h_full()
                                .pl(px(design::MD))
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.take_keyboard(true, window, cx)))
                                .child(self.field.clone()),
                        )
                        .when(!has_text && !typing, |this| {
                            this.children(caps.reply.map(|key| crate::probe::named(keycaps::cap(key, theme.field_ground(), &theme), || "rail-reply-key".into())))
                        })
                        .child(send),
                    || "rail-reply".into(),
                );
                div().w_full().h(px(REPLY as f32)).flex_none().flex().items_center().child(field)
            }
        };
        // The foot under the field: what Escape does (once a key was pressed in the card, or while an answer is held), and at its right the buttons that are words, the
        // main one last, as every foot of the cards is. What Escape does is said in the words of the one table of keys (`keys_line`: one word for each act wherever it is said).
        let foot = div().w_full().h(px(FOOTER as f32)).flex_none().flex().items_center().gap(px(design::XS));
        let foot = match &card.pending {
            Some(held) if matches!(held.stage, rail::Stage::Held | rail::Stage::Kept(_)) => foot.child(esc_hint(design::keys_line::TAKE_BACK.word, theme)),
            Some(held) if matches!(held.stage, rail::Stage::Failed(_)) => foot.child(esc_hint(design::keys_line::DISMISS.word, theme)),
            Some(_) => foot,
            None => {
                // Stop is quiet like the others and takes the red only under the pointer: the one press of the card that is destructive (`action_button`'s `harm`).
                let stop = tools.contains(&Tool::Stop).then(|| {
                    let (pill, key) = (pill.clone(), key.clone());
                    crate::probe::named(
                        agent_row::action_button("rail-stop", crate::controls::stop_mark, tr!("Stop"), Some(theme.danger), theme),
                        || "rail-stop".into(),
                    )
                    .on_click(move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Interrupt(key.clone()), cx))
                });
                let seen = tools.contains(&Tool::Seen).then(|| {
                    let (pill, key) = (pill.clone(), key.clone());
                    crate::probe::named(agent_row::action_button("rail-seen", check_mark, tr!("Seen"), None, theme), || "rail-seen".into())
                        .on_click(move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Clear(key.clone()), cx))
                });
                // The key of Seen is a cap beside its button, on the card's own ground as the Esc at the left stands on it (`keycaps::cap` takes the ground it stands on).
                let seen_key = seen.as_ref().and(caps.seen).map(|key| {
                    crate::probe::named(keycaps::cap(key, design::fill(&theme, Tone::Floating), &theme), || "rail-seen-key".into())
                });
                foot.child(if caps.esc { esc_hint(design::keys_line::CLOSE.word, theme) } else { div().flex_1() })
                    // The buttons stand against each other as those of the card over the Thread's field do: a picture of `BUTTON` points each.
                    .child(div().flex().flex_none().items_center().child(open).children(stop).children(seen))
                    .children(seen_key)
            }
        };
        div().w_full().flex_none().flex().flex_col().gap(px(FOOT_GAP as f32)).child(inside).child(foot)
    }
}

impl Render for CardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        forget_card_probes();
        let state = self.state.read(cx);
        let theme = state.theme;
        let mono = state.mono.clone();
        let Some(card) = state.card.clone() else {
            return div().size_full().into_any_element();
        };
        // While a card is handed over to this one, what stood is drawn first, going, and then this, coming (`rail::hand_over`).
        let (card, shows) = self.handed(card, theme, window, cx);
        if self.hands_over {
            self.shown = Some((card.clone(), shows));
        }
        // The runs of the schedules are no agent: their card is a list.
        if card.agent.key.1 == crate::runs_inbox::ENTRY {
            return self.runs_card(&card, cx);
        }
        let agent = card.agent.clone();
        let tone = tone(agent.look, &theme);
        let has_text = !self.field.read(cx).text().trim().is_empty();
        let pill = self.state.clone();

        // The card is a column of sections with `BLOCK` between them, the one gap between blocks, and no line but the head's own rule: the head (its line and the line of
        // facts), the body (when the agent has anything to say) and the composer. `rail::card_height_with` counts the same sections.
        let blocks = rail::blocks_of(&card, rail::limits_told(&agent));
        let header = self.header(&card, theme, cx);
        let typing = self.typing(window, cx);
        let composer = self.composer(&card, tone, theme, has_text, typing, cx);
        let body = (!blocks.is_empty()).then(|| {
            let column = blocks
                .iter()
                .fold(div().w_full().flex_none().flex().flex_col().gap(px(rail::BLOCK as f32)), |column, block| {
                    column.child(block_view(block, &card, tone, &mono, &pill, theme))
                });
            crate::probe::named(div().flex_1().min_h_0().overflow_hidden(), || "rail-card-body".into())
                .child(crate::probe::named(column, || "rail-card-blocks".into()))
        });

        div()
            .relative()
            .size_full()
            .p(px(PAD as f32))
            .when(shows < 1.0, |root| root.opacity(shows))
            .key_context("RailCard")
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::on_key))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter" {
                    cx.stop_propagation();
                    this.send(window, cx);
                }
            }))
            .child(crate::probe::named(
                frame(&theme).gap(px(rail::BLOCK as f32)).child(header).when_some(body, |this, body| this.child(body)).child(composer),
                || "rail-card".into(),
            ))
            .into_any_element()
    }
}

// ---- the bubble ----------------------------------------------------------

/// The bubble beside a tile that the pointer has rested on: what the tile is, in a few lines, on the card's own surface and
/// with its pointer tab, so that it reads as a small card. It is a window of its own, which the tiles' windows do not give
/// way to, and it lies beside the pill and not over a tile: a click on a tile is the pill's.
pub struct TipView {
    state: Entity<RailState>,
    /// What it says: the shell tells it when the pointer rests on another tile, and it keeps what it said while it goes away.
    tip: rail::Tip,
}

impl TipView {
    pub fn new(state: Entity<RailState>, tip: rail::Tip) -> Self {
        TipView { state, tip }
    }

    /// The pointer went on to another tile: the bubble stays and says that tile's lines.
    pub fn say(&mut self, tip: rail::Tip, cx: &mut Context<Self>) {
        if self.tip != tip {
            self.tip = tip;
            cx.notify();
        }
    }
}

impl Render for TipView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        forget_tip_probes();
        let state = self.state.read(cx);
        let (theme, side) = (state.theme, state.side);
        let chip = self.tip.chip.clone();
        let lines = self.tip.lines.iter().enumerate().map(|(at, line)| {
            let chip = chip.clone();
            let color = match line.tone {
                // The sentence at the head is in the ink of a title whatever it says: how the agent stands is the DOT before it (build161 item 4).
                rail::TipTone::Plain | rail::TipTone::State(_) => theme.text,
                rail::TipTone::Quiet => theme.text_dim,
                rail::TipTone::Limit(level) => level_tone(level, &theme),
            };
            let dot = match line.tone {
                rail::TipTone::State(look) if at == 0 => Some(tone(look, &theme)),
                _ => None,
            };
            let (size, height, weight) = if at == 0 {
                (rail::TIP_TITLE_SIZE, rail::TIP_TITLE_LINE, FontWeight::SEMIBOLD)
            } else {
                (rail::TIP_TEXT_SIZE, rail::TIP_LINE, FontWeight::NORMAL)
            };
            crate::probe::named(
                div()
                    .w_full()
                    .h(px(height as f32))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(rail::TIP_DOT_GAP as f32))
                    .text_size(px(size as f32))
                    .line_height(px(height as f32))
                    .font_weight(weight)
                    .text_color(color)
                    .children(dot.map(|colour| crate::probe::named(widgets::dot(colour, rail::TIP_DOT as f32), || "rail-tip-dot".into())))
                    .child(div().flex_1().min_w_0().truncate().child(SharedString::from(line.words.clone())))
                    // The key that opens the tile's card, as a small cap at the end of the first line.
                    .children(chip.filter(|_| at == 0).map(|chip| crate::probe::named(crate::controls::key_cap(chip, &theme), || "rail-tip-key".into()))),
                move || format!("rail-tip-{}", at + 1),
            )
        });
        div()
            .relative()
            .size_full()
            .p(px(PAD as f32))
            .child(card_beak(side, theme))
            .child(crate::probe::named(
                tray(&theme)
                    .relative()
                    .size_full()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .px(px(rail::TIP_INSET_X as f32))
                    .py(px(rail::TIP_INSET_Y as f32))
                    .text_color(theme.text)
                    .children(lines),
                || "rail-tip".into(),
            ))
    }
}

// ---- keeping the windows -------------------------------------------------

thread_local! {
    /// The windows that are the rail's, so that the app does not wait for
    /// them when the last window of Cursio is closed.
    static PANELS: RefCell<HashSet<WindowId>> = RefCell::new(HashSet::new());
}

/// Whether a window is one of the rail's.
pub fn is_panel(id: WindowId) -> bool {
    PANELS.with(|panels| panels.borrow().contains(&id))
}

/// One of the two windows.
struct Panel {
    handle: AnyWindowHandle,
    view: gpui_kit::AnyEntity,
    id: WindowId,
    native: Option<Rc<Native>>,
    /// Where it is now: a new move starts from here.
    at: Rc<RefCell<PanelLook>>,
    /// Where it is going, which asking for again changes nothing of.
    target: PanelLook,
    /// How much of it shows: it fades in as it arrives.
    alpha: Rc<Cell<f64>>,
    motion: Option<Task<()>>,
}

/// How long a step of a move takes, and how many a move has.
const STEP: Duration = Duration::from_millis(15);
const STEPS: usize = 9;

/// How many steps the plate takes to go from one agent's card to another's: as many as `Motion::BASE` holds, so that the card's top and height arrive in the time of a small
/// move and not in the 135 ms of a card that opens (`rail::hand_over`).
const HAND_STEPS: usize = (widgets::Motion::BASE.as_millis() / STEP.as_millis()) as usize;

/// How far a panel comes from when it appears.
const SLIDE: f64 = 26.0;

/// The looks a panel passes on its way from `from` to `to`: the steps of `panel::glide`, or the one look it ends on where motion is not wanted (Reduce
/// motion, a scripted run), so that the panel is there, and whole, in one step, as every other move of the window is.
fn way(from: &PanelLook, to: &PanelLook, steps: usize) -> Vec<PanelLook> {
    panel::glide(from, to, if widgets::moves() { steps } else { 1 })
}

/// Whether a panel that is put away goes moving: it is asked to (`animated`) and motion is wanted. Otherwise it is gone at once.
fn leaves_moving(animated: bool) -> bool {
    animated && widgets::moves()
}

/// The shell's part of the rail.
pub struct Host {
    pub state: Entity<RailState>,
    /// The plate: ONE window for the column of tiles and, when a card is open, the card (`rail::plate`).
    pill: Option<Panel>,
    /// The pill's own window and the card's, as they are going to be: not windows, the boxes the plate is made of (`looks`).
    boxes: Option<(Frame, Option<Frame>)>,
    /// The card of the plate, which the plate makes (`Pill::keep_the_card`).
    card_slot: Rc<RefCell<Option<Entity<CardView>>>>,
    /// The bubble beside the tile the pointer rests on, and what it says.
    tip: Option<Panel>,
    said: Option<rail::Tip>,
    /// Where the pointer is among the tiles, by the clock of `began`, and the call that comes when a rest or a leaving is over.
    rest: rail::Rest,
    began: Instant,
    rest_wake: Option<Task<()>>,
    /// Which tile the pointer means to have the card of, while a card is open, and the tile it was found to have rested on until the shell has taken it (`rail::hand_over`).
    intent: rail::hand_over::Intent,
    meant: Option<usize>,
    /// The pill's and the card's boxes while a card is open, read by `card_watch`.
    frames: Rc<Cell<Option<(Frame, Frame)>>>,
    card_watch: Option<Task<()>>,
    pub show: Show,
    pub side: Side,
    /// Where along the edge it is: `rail::MIDDLE` unless the user moved it.
    pub at: f64,
    dismissed: Dismissal,
    /// The card was asked for with the inbox key: the rail is there for it
    /// whether or not Cursio's window is in front.
    forced: bool,
    /// The pointer is on the rail: the strip it shrinks to is the pill for as
    /// long as it is.
    hovered: bool,
    /// What the pill is now: the strip at the edge, or the pill.
    tucked: bool,
    /// What peeks out of the strip (`rail::peek`): the rule of it, whether the setting lets it, whether Cursio's window was in front at the last look,
    /// whether the rail was wanted, and the call that comes when the peek on the plate is to end by itself.
    plan: rail::peek::Plan,
    pub peeks: RailPeeks,
    front: bool,
    was_wanted: bool,
    peek_wake: Option<Task<()>>,
    /// A hand that pulls the plate away from the edge, as the shell reads it (`rail::pull`): the plate is drawn stretched, with a bell, in a window that holds both.
    pull: Option<rail::pull::Pull>,
    /// Whether the rail is pinned out: a pull let go of past the threshold keeps it as the pill when the pointer leaves, and one more gives it back to its rest.
    /// It is kept for the life of the process and not longer.
    pinned: bool,
    /// The tile that files are dragged over, counted from the top: its bubble says what letting go does, at once, and the rest of the pointer is not waited for.
    dropping: Option<usize>,
    /// What the agents did when the rail was last drawn (`rail::doings_version`): it is not in `Agent`, and a card draws again for it.
    doings: u64,
    /// A test: windows open only where there is no real screen to put them on.
    panels_allowed: bool,
    /// Whether a peek may come (`peeks_in`): where a script drives the window, only when the script says so.
    peeks_allowed: bool,
    scripted: bool,
    dark: bool,
    /// The theme as the shell last gave it, before the rail's windows were dressed in it (`glass::for_the_rail`): the dressing is made when this changes and not at each look.
    source: Theme,
}

/// The shape of the bubble's glass, in a window of this size: as round as a control is, for it is a small thing.
pub fn tip_shapes(size: (f64, f64)) -> Vec<Shape> {
    vec![Shape { x: PAD, y: PAD, w: size.0 - 2.0 * PAD, h: size.1 - 2.0 * PAD, radius: f64::from(Form::Control.corner().points()) }]
}

fn in_rect(rect: Frame, (x, y): (f64, f64)) -> bool {
    x >= rect.x && x <= rect.x + rect.w && y >= rect.y && y <= rect.y + rect.h
}

/// Whether `at` lies inside the pill's or the card's frame.
pub fn in_rail_panels(at: (f64, f64), pill: Frame, card: Frame) -> bool {
    in_rect(pill, at) || in_rect(card, at)
}

/// Whether a mouse press at `at` should close the open card.
/// A press on the card or the pill, a drag that began inside either panel, or a press while a typed
/// reply or a held answer is in the card never closes it.
pub fn should_close_card_on_press(
    at: (f64, f64),
    pill: Frame,
    card: Frame,
    typing_or_held: bool,
    began_inside: bool,
) -> bool {
    !typing_or_held && !began_inside && !in_rail_panels(at, pill, card)
}

/// Where the rail's boxes are for the given agents and card, `at` along the
/// edge: the pill's window (or the sliver's, when `tucked`) and, when a card is
/// open, the card's, which touches the pill's column: the plate is made of the
/// two (`plate_look`), and none of them has glass, because the floating tone
/// is solid and no glass can be cut to the plate's shape (`rail::plate`).
pub fn looks(
    area: Frame,
    side: Side,
    at: f64,
    agents: &[Agent],
    card: Option<&Card>,
    tucked: bool,
) -> (PanelLook, Option<PanelLook>) {
    if tucked {
        let sliver = PanelLook { frame: rail::sliver_frame(area, side, at), shapes: Vec::new(), parts: None };
        return (sliver, None);
    }
    // The pill has a slot for each pane that no other pane holds (see `rail::arrange`), and is as tall as that.
    let slots = rail::slot_count(agents);
    let size = rail::rail_size(slots);
    let frame = rail::rail_frame(area, size, side, at);
    let pill = PanelLook { frame, shapes: Vec::new(), parts: None };
    let card = card.map(|card| {
        // The card of a pane that stands under another opens level with the tile of the one it stands under.
        let at = rail::slot_of(agents, &card.agent.key).map_or(0, |at| at.min(rail::seats(slots).0.saturating_sub(1)));
        let size = (CARD_WIDTH, rail::card_height(card));
        let frame = rail::card_frame_with(area, frame, size, side, rail::dot_level(frame, at), 0.0);
        PanelLook { frame, shapes: Vec::new(), parts: None }
    });
    (pill, card)
}

/// The look of the plate's window: the pill's, widened to hold the card when one is open, with the parts that say where the column and the card are in
/// it, and stretched, with a bell, while a hand pulls it. The sliver has no parts and is its own look.
fn plate_look(pill: &PanelLook, card: Option<&PanelLook>, side: Side, tucked: bool, pull: Option<rail::pull::Pull>) -> PanelLook {
    if tucked {
        return pill.clone();
    }
    let mut made = rail::plate::plate(pill.frame, card.map(|look| look.frame), side);
    // A hand that pulls the plate stretches it and grows a bell out of it toward the hand: the window grows to hold both.
    if let Some(pull) = pull {
        made = rail::plate::pulled(made, side, pull.shift(), pull.reach(), pull.level);
    }
    PanelLook { frame: made.frame, shapes: Vec::new(), parts: Some(made.parts) }
}

/// The look of the plate's window while an agent peeks out of the strip: the column of ONE tile at the edge and, on its inner side and touching it, the room for
/// the words, as if a card `rail::peek::WORDS` wide were open beside a pill of one agent (`rail::plate`): a plate 150 points wide and one slot tall, in the window
/// that holds it and its margin. The strip's window grows into it and goes back (`Host::glide`) as the pill's does.
pub fn peek_look(area: Frame, side: Side, at: f64) -> PanelLook {
    let pill = rail::rail_frame(area, rail::rail_size(1), side, at);
    let size = (rail::peek::WORDS + 2.0 * PAD, pill.h);
    let card = rail::card_frame_with(area, pill, size, side, pill.y + pill.h / 2.0, 0.0);
    let made = rail::plate::plate(pill, Some(card), side);
    PanelLook { frame: made.frame, shapes: Vec::new(), parts: Some(made.parts) }
}

/// Where a panel is opened: `SLIDE` out of its place toward the edge it is next to, for the system to move it in (`slides`), or in its place when
/// nothing will move it (a window that the system cannot move stays where it began, and would be partly past the edge of the screen for good).
fn edge_start(look: &PanelLook, toward: Side, slides: bool) -> PanelLook {
    if !slides {
        return look.clone();
    }
    let push = match toward {
        Side::Right => SLIDE,
        Side::Left => -SLIDE,
    };
    PanelLook { frame: Frame { x: look.frame.x + push, ..look.frame }, shapes: look.shapes.clone(), parts: look.parts }
}

/// Where the bubble of the tile at `slot` is, of a window as big as `size`: on the inner side of the rail and level with the
/// tile, where its card would be, and kept inside `area`.
pub fn tip_look(area: Frame, side: Side, at: f64, agents: &[Agent], slot: usize, size: (f64, f64)) -> PanelLook {
    let (pill, _) = looks(area, side, at, agents, None, false);
    let frame = rail::card_frame(area, pill.frame, size, side, rail::dot_level(pill.frame, slot));
    PanelLook { frame, shapes: tip_shapes(size), parts: None }
}

/// Whether a peek may come where `scripted` says that a script drives the window: only when the script says so (`CURSIO_RAIL_PEEKS`, `asked`), so that a picture
/// never depends on how long the script took to reach it, and one that waits for a state and then points at the rail finds the rail where it was.
fn peeks_in(scripted: bool, asked: bool) -> bool {
    !scripted || asked
}

impl Host {
    pub fn new(
        theme: Theme,
        mono: SharedString,
        show: Show,
        side: Side,
        scripted: bool,
        cx: &mut App,
    ) -> Host {
        // The windows of the rail have nothing behind them on Windows, whatever look the window wears: they are drawn in the scheme's solid colours there (`glass::for_the_rail`).
        let worn = crate::glass::for_the_rail(theme, crate::caption::windows_window());
        let state = cx.new(|_| RailState { theme: worn, mono, agents: Vec::new(), card: None, side, tucked: false, peek: None });
        Host {
            state,
            pill: None,
            boxes: None,
            card_slot: Rc::default(),
            tip: None,
            said: None,
            rest: rail::Rest::default(),
            began: Instant::now(),
            rest_wake: None,
            intent: rail::hand_over::Intent::default(),
            meant: None,
            frames: Rc::new(Cell::new(None)),
            card_watch: None,
            show,
            side,
            at: rail::MIDDLE,
            dismissed: Dismissal::none(),
            forced: false,
            hovered: false,
            tucked: false,
            plan: rail::peek::Plan::default(),
            peeks: RailPeeks::default(),
            front: false,
            was_wanted: false,
            peek_wake: None,
            pull: None,
            pinned: false,
            dropping: None,
            doings: 0,
            // A scripted run on a real screen must not put windows on it; one
            // that has no screen (the offscreen build) may.
            panels_allowed: !scripted || cfg!(feature = "offscreen") || std::env::var_os("CURSIO_RAIL_PANELS").is_some(),
            peeks_allowed: peeks_in(scripted, std::env::var_os("CURSIO_RAIL_PEEKS").is_some()),
            scripted,
            dark: theme.appearance == crate::theme::Appearance::Dark,
            source: theme,
        }
    }

    pub fn dismiss(&mut self, urgent: usize) {
        self.dismissed = Dismissal::at(urgent);
        self.forced = false;
        self.hovered = false;
    }

    /// The user asked for the rail: it stays until they send it away again.
    pub fn undismiss(&mut self) {
        self.dismissed = Dismissal::none();
    }

    /// Whether the rail is held on the screen for a card that was asked for.
    pub fn forced(&self) -> bool {
        self.forced
    }

    pub fn force(&mut self, on: bool) {
        self.forced = on;
    }

    /// The pointer is on the rail, or is not.
    pub fn set_hovered(&mut self, on: bool) {
        self.hovered = on;
    }

    pub fn hovered(&self) -> bool {
        self.hovered
    }

    /// A hand pulls the plate away from the edge (`Some`), or lets go of it (`None`): the plate is stretched and has its bell where the hand is, at once,
    /// as the hand goes, and the window with it.
    pub fn pull(&mut self, pull: Option<rail::pull::Pull>, cx: &mut Context<Shell>) {
        if self.pull == pull {
            return;
        }
        self.pull = pull;
        self.follow(self.at, self.side, cx);
        // The bell follows a hand that goes along the edge with the window as it is: nothing says that the plate is to be drawn again, so it is told.
        if let Some(panel) = &self.pill {
            let _ = panel.handle.update(cx, |_, window, _| window.refresh());
        }
    }

    /// Whether the rail is pinned out (`rail::pull`).
    pub fn pinned(&self) -> bool {
        self.pinned
    }

    /// Pins the rail out, or gives it back to its rest. The rail is put in order again by the shell, which asks for it.
    pub fn set_pinned(&mut self, on: bool) {
        self.pinned = on;
    }

    /// Where the plate's window is now and what is drawn in it, the bell of a pull included: for the rail's report.
    pub fn plate(&self) -> Option<PanelLook> {
        self.pill.as_ref().map(|panel| panel.at.borrow().clone())
    }

    /// Where the column of tiles stands in the plate's window as it is now. With a card open the window is the card's too and the column is at the edge's side of it, not
    /// at the corner, so whatever presses a tile asks; the sliver has no column.
    pub fn column(&self) -> Option<rail::plate::Rect> {
        self.plate().and_then(|look| look.parts).map(|parts| parts.column)
    }

    /// Whether the pointer is to be looked for: the sliver that the rail
    /// shrinks to opens for it, and whether it is on the rail is what a card
    /// that is open waits on to close.
    pub fn watches_the_pointer(&self) -> bool {
        self.show != Show::Never && self.pill.is_some() && self.panels_allowed && !self.scripted
    }

    /// Whether the pointer, at `at`, is on the rail: on the pill, or on the
    /// strip, as it is where it is going (a window that is still on its way
    /// is not what the hand is aiming at).
    pub fn pointer_on(&self, at: (f64, f64)) -> bool {
        let Some(panel) = &self.pill else {
            return false;
        };
        rail::on_the_rail(panel.target.frame, self.side, at)
    }

    /// The tile of the pill (counted from the top) that the pointer, at `at`, is on, as the pill is where it is going.
    pub fn slot_under(&self, at: (f64, f64), cx: &App) -> Option<usize> {
        let (pill, _) = self.boxes.filter(|_| !self.tucked && self.pill.is_some())?;
        rail::slot_at(pill, self.side, rail::slot_count(&self.state.read(cx).agents), at)
    }

    /// Whether the pointer, at `at`, is near enough the rail to be on its way to it.
    pub fn pointer_near(&self, at: (f64, f64)) -> bool {
        let Some(panel) = &self.pill else {
            return false;
        };
        rail::near_the_rail(panel.target.frame, at, rail::FAR_FROM_RAIL)
    }

    pub fn visible(&self) -> bool {
        self.pill.is_some()
    }

    /// Whether the rail is on: not turned off, and not sent away.
    pub fn enabled(&self) -> bool {
        self.show != Show::Never && !self.dismissed.is_set()
    }

    /// The windows have the colours of Cursio's window: when the user switches
    /// between light and dark, or to another scheme, they follow.
    pub fn set_theme(&mut self, theme: Theme, cx: &mut App) {
        // The shell says it at each look at the rail: what is made of it is made when it changes.
        if self.source == theme {
            return;
        }
        self.source = theme;
        let dark = theme.appearance == crate::theme::Appearance::Dark;
        // What the windows of the rail wear is the scheme's solid colours on Windows, where nothing is behind them (`glass::for_the_rail`).
        let theme = crate::glass::for_the_rail(theme, crate::caption::windows_window());
        // Their colours follow every change of look, one scheme to another of the same family too.
        if self.state.read(cx).theme != theme {
            self.state.update(cx, |state, cx| {
                state.theme = theme;
                cx.notify();
            });
        }
        if dark == self.dark {
            return;
        }
        self.dark = dark;
        for panel in [&self.pill, &self.tip].into_iter().flatten() {
            if let Some(native) = &panel.native {
                native.tint(self.dark);
            }
        }
    }

    /// `rail_everywhere` was changed: what the windows that are open ask of the system is asked again, and the ones
    /// that open later ask it too.
    pub fn set_everywhere(&mut self, on: bool) {
        #[cfg(target_os = "macos")]
        crate::macos::set_rail_everywhere(on);
        #[cfg(not(target_os = "macos"))]
        let _ = on;
        for panel in [&self.pill, &self.tip].into_iter().flatten() {
            if let Some(native) = &panel.native {
                native.apply_plan();
            }
        }
    }

    /// What the system has of the rail's windows that are open, for `cursio rail status`.
    pub fn panel_facts(&self) -> Vec<crate::railstatus::PanelFacts> {
        [("pill", &self.pill)]
            .into_iter()
            .filter_map(|(which, panel)| panel.as_ref()?.native.as_ref()?.facts(which))
            .collect()
    }

    /// Whether the rail is to be on the screen, given how things are.
    pub fn wanted(&mut self, agents: &[Agent], window_in_front: bool) -> bool {
        // The limits of the agents are read only while Cursio is the app in front (see `limits`), which is said here.
        crate::limits::set_front(window_in_front);
        // What peeks out of the strip is told no news while the window is in front: its tabs say it there.
        self.front = window_in_front;
        let urgent = Tally::of(agents).urgent();
        let dismissed = self.dismissed.holds(urgent);
        // Asked for with the key: it is there, in front or not, unless it is turned off.
        if self.forced && self.show != Show::Never && !agents.is_empty() {
            return true;
        }
        rail::wanted(self.show, rail::shown_count(agents), window_in_front, dismissed)
    }

    /// Puts what the windows show in order, and the windows with it: opened
    /// when there is something to show, moved when what they show changed
    /// size, closed when there is nothing more to say.
    pub fn sync(
        &mut self,
        agents: Vec<Agent>,
        card: Option<Card>,
        wanted: bool,
        cx: &mut Context<Shell>,
    ) {
        let card = card.filter(|_| wanted);
        let side = self.side;
        // Which panes stand under which slot: the card of a slot lists them, and its height counts them.
        rail::set_family(&agents);
        // The limits of the agents, for the card of an agent, are read now and then out of the way of the window: not
        // when the rail is turned off, and (see `limits::wanted`) not while Cursio is not in front, nor more than once
        // a minute. What it finds is there for the next time the card is put in order.
        if self.show != Show::Never && crate::limits::wanted() {
            let state = self.state.clone();
            cx.spawn(async move |_, cx| {
                if cx.background_executor().spawn(async { crate::limits::poll() }).await.is_some() {
                    // The card draws from what was read: it is told to draw again.
                    state.update(cx, |_, cx| cx.notify());
                }
            })
            .detach();
        }
        if !wanted {
            // Away, the pointer is not on it.
            self.hovered = false;
        }
        self.was_wanted = wanted;
        // What peeks out of the strip (`rail::peek`) is looked at every time, with nothing on the plate too: it is by how the agents were at the last
        // look that it knows what is news. A peek on the plate is HELD by the pointer on it, not turned into the pill.
        let showing = self.plan.is_showing();
        let at_rest = rail::tucked(self.show, card.is_some(), self.forced, self.hovered && !showing, self.pinned);
        let peek = self.plan.step(rail::peek::Moment {
            at: self.clock(),
            agents: &agents,
            rest: at_rest && wanted,
            front: self.front,
            allowed: self.peeks == RailPeeks::Briefly && self.panels_allowed && self.peeks_allowed,
            held: self.hovered && showing,
        });
        self.wake_peek(cx);
        let tucked = rail::tucked(self.show, card.is_some(), self.forced, self.hovered && peek.is_none(), self.pinned);
        // A card that goes to another agent's tile is handed over: the plate glides to the new card over `Motion::BASE` and what is in the card gives way to what comes
        // (`rail::hand_over`, `CardView`). Where motion is not wanted it is put there in one step, as a card that opens is.
        let hands_over = widgets::moves()
            && matches!((self.state.read(cx).card.as_ref(), card.as_ref()), (Some(was), Some(now)) if was.agent.key != now.agent.key);
        if card.is_none() {
            self.intent.forget();
            self.meant = None;
        }
        let doings = std::mem::replace(&mut self.doings, rail::doings_version());
        let said_more = doings != self.doings;
        self.state.update(cx, |state, cx| {
            if state.agents != agents
                || state.card != card
                || state.side != side
                || state.tucked != tucked
                || state.peek != peek
                || said_more
            {
                state.agents = agents.clone();
                state.card = card.clone();
                state.side = side;
                state.tucked = tucked;
                state.peek = peek.clone();
                cx.notify();
            }
        });
        self.tucked = tucked;
        if !wanted || !self.panels_allowed {
            self.close(true, cx);
            self.close_card();
            self.boxes = None;
            return;
        }
        let (area, ceiling) = panel::area(self.scripted);
        let (pill, card_look) = looks(area, self.side, self.at, &agents, card.as_ref(), tucked);
        self.keep_boxes(&pill, card_look.as_ref());
        let plate = self.plate_of(area, &pill, card_look.as_ref(), peek.is_some());
        self.place_pill(plate, ceiling, if hands_over { HAND_STEPS } else { STEPS }, cx);
        if card_look.is_some() {
            self.watch_card(cx);
        } else {
            self.close_card();
        }
        // The bubble follows its tile when the tiles move or change, and goes when a card opens.
        self.tell(self.rest.shown(), cx);
    }

    /// The pointer is on the tile at `slot` (counted from the top) or on none, as the shell found it by looking for the pointer:
    /// what the bubble does follows.
    pub fn pointer_over(&mut self, slot: Option<usize>, cx: &mut Context<Shell>) {
        let shown = self.rest.over(slot, self.clock());
        self.tell(shown, cx);
    }

    /// Files are dragged over the tile at `slot` (counted from the top), or no longer are: its bubble says what letting go does, at once, and goes when
    /// the files do. A tile is told of only when it takes a drop (`Pill::dragged_over`).
    pub fn dropping(&mut self, slot: Option<usize>, cx: &mut Context<Shell>) {
        if self.dropping == slot {
            return;
        }
        self.dropping = slot;
        self.tell(self.rest.shown(), cx);
    }

    /// A tile's own hover says that the pointer came onto it, or went off it. It is heard only where the shell does not look for
    /// the pointer (a test): where it does, the looks say it, and a window that is not in front is not told in a way that can be
    /// relied on.
    pub fn circle_hovered(&mut self, slot: usize, on: bool, cx: &mut Context<Shell>) {
        if self.watches_the_pointer() {
            return;
        }
        let shown = self.rest.hover(slot, on, self.clock());
        self.tell(shown, cx);
    }

    /// Milliseconds on the clock that the rest of the pointer is kept by.
    fn clock(&self) -> u64 {
        u64::try_from(self.began.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// Makes the bubble that of the tile `shown`, or puts it away.
    fn tell(&mut self, shown: Option<usize>, cx: &mut Context<Shell>) {
        // The card says all of it, and would lie under the bubble; the sliver has no tiles to rest on.
        let blocked = self.pill.is_none() || self.tucked || self.state.read(cx).card.is_some();
        // Files over a tile say what letting go does, whatever the pointer's rest says.
        let dropping = self.dropping;
        let shown = dropping.or(shown);
        let tip = shown.filter(|_| !blocked).and_then(|slot| {
            let agents = self.state.read(cx).agents.clone();
            let heads = rail::heads(&agents);
            let head = heads.get(slot).filter(|_| slot < rail::seats(heads.len()).0)?;
            let tip = rail::tip_of(head, slot, dropping, crate::limits::said_for(&head.name).as_ref());
            Some((slot, tip, agents))
        });
        // Where the pointer cannot rest (a card is open, the tile is gone), it has to start again.
        if shown.is_some() && tip.is_none() {
            self.rest.forget();
        }
        match tip {
            Some((slot, tip, agents)) => {
                let (area, ceiling) = panel::area(self.scripted);
                let look = tip_look(area, self.side, self.at, &agents, slot, rail::tip_size_with_chip(&tip.lines, tip.chip.as_deref()));
                self.place_tip(look, tip, ceiling, cx);
            }
            None => self.close_tip(true, cx),
        }
        self.wake_when_rested(cx);
    }

    /// Calls `tell` again when a rest on a tile, or a leaving, is over, if nothing is said before: the pointer that does not
    /// move says nothing.
    fn wake_when_rested(&mut self, cx: &mut Context<Shell>) {
        let now = self.clock();
        let wait = [self.rest.wait(now), self.intent.wait(now)].into_iter().flatten().min();
        self.rest_wake = wait.map(|ms| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(ms + 1)).await;
                let _ = this.update(cx, |shell, cx| shell.rail_rested(cx));
            })
        });
    }

    /// A rest on a tile, or a leaving, may be over: the pointer has not moved since. So may be the time of a peek on the plate: when it is
    /// up, the rail is put in order again as it was, and the peek goes if its time is over.
    pub fn rested(&mut self, cx: &mut Context<Shell>) {
        if self.plan.wake_in(self.clock()) == Some(0) {
            let (agents, card) = {
                let state = self.state.read(cx);
                (state.agents.clone(), state.card.clone())
            };
            self.sync(agents, card, self.was_wanted, cx);
        }
        // The pointer may have stayed on a tile long enough for the card to go to it: it is looked for where it is now.
        if self.intent.wait(self.clock()) == Some(0) {
            let slot = panel::pointer(self.scripted).and_then(|at| self.slot_under(at, cx));
            self.mean(slot, cx);
        }
        let shown = self.rest.tick(self.clock());
        self.tell(shown, cx);
    }

    /// Whether the card that is open goes to the tile of `key` now. `may` says that it can at all: a card is open, it is another agent's, and no answer is held. The pointer
    /// coming onto a tile is a wish and no more: where motion is wanted and the pointer is looked for, the tile has to keep it for `rail::hand_over::INTENT`, so a hand on its
    /// way along the column opens none of the cards it passes over, and the host says the tile it rested on when the time is up (`rested`), which this is asked about again.
    /// Where motion is not wanted, or the pointer is not looked for (a test), it is at once, as it always was.
    pub fn peek_now(&mut self, key: &Key, may: bool, cx: &mut Context<Shell>) -> bool {
        if !may {
            self.intent.forget();
            self.meant = None;
            return false;
        }
        if !widgets::moves() || !self.watches_the_pointer() {
            return true;
        }
        let slot = rail::slot_of(&self.state.read(cx).agents, key);
        if slot.is_some() && self.meant.take() == slot {
            return true;
        }
        self.mean(slot, cx);
        false
    }

    /// The pointer is on `slot` (none: on no tile): once it has had a tile for the intent, the shell is told of it as a peek, and `meant` holds the tile until the shell takes it.
    fn mean(&mut self, slot: Option<usize>, cx: &mut Context<Shell>) {
        let now = self.clock();
        let granted = match self.open_slot(cx) {
            Some(open) => self.intent.over(slot, Some(open), now),
            None => {
                self.intent.forget();
                None
            }
        };
        let key = granted.and_then(|slot| rail::heads(&self.state.read(cx).agents).get(slot).map(|agent| agent.key.clone()));
        if let Some(key) = key {
            self.meant = granted;
            emit(&self.state, RailEvent::Peek(key), cx);
        }
        self.wake_when_rested(cx);
    }

    /// The tile the open card is on, counted from the top.
    fn open_slot(&self, cx: &App) -> Option<usize> {
        let state = self.state.read(cx);
        state.card.as_ref().and_then(|card| rail::slot_of(&state.agents, &card.agent.key))
    }

    /// Calls `rested` when the peek on the plate is to end by itself, if nothing is said before (none is called while the pointer keeps it).
    fn wake_peek(&mut self, cx: &mut Context<Shell>) {
        self.peek_wake = self.plan.wake_in(self.clock()).map(|ms| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(ms + 1)).await;
                let _ = this.update(cx, |shell, cx| shell.rail_rested(cx));
            })
        });
    }

    /// The look of the plate's window: the peek's while one is on the strip, else the pill's with its card, or the strip itself (`plate_look`).
    fn plate_of(&self, area: Frame, pill: &PanelLook, card: Option<&PanelLook>, peeking: bool) -> PanelLook {
        if peeking && self.tucked {
            peek_look(area, self.side, self.at)
        } else {
            plate_look(pill, card, self.side, self.tucked, self.pull)
        }
    }

    /// Opens a window that does not take the keyboard: the card is for
    /// whoever has it to look at, and takes it only when the reply is clicked.
    fn open<V: Render>(
        &mut self,
        start: &PanelLook,
        ceiling: f64,
        cx: &mut Context<Shell>,
        build: impl FnOnce(Entity<RailState>, Rc<RefCell<PanelLook>>, &mut Window, &mut App) -> Entity<V>,
    ) -> Option<Panel> {
        let state = self.state.clone();
        let natives: Rc<RefCell<Option<Native>>> = Rc::new(RefCell::new(None));
        let options = panel::options(start.frame, ceiling, false);
        // Where the window is now: what the plate draws itself from, and a new move starts from.
        let at = Rc::new(RefCell::new(start.clone()));
        let made = {
            let (natives, at) = (natives.clone(), at.clone());
            panel::open(options, &start.shapes, self.dark, cx, move |window, cx| {
                if let Some(native) = Native::of(window) {
                    // Nothing of it shows until it is in place.
                    native.fade(0.0);
                    *natives.borrow_mut() = Some(native);
                }
                build(state, at, window, cx)
            })
        };
        match made {
            Ok((handle, view)) => {
                let id = handle.window_id();

                PANELS.with(|panels| panels.borrow_mut().insert(id));
                let native = natives.borrow_mut().take().map(Rc::new);
                Some(Panel {
                    handle,
                    view: view.into_any(),
                    id,
                    native,
                    at,
                    target: start.clone(),
                    alpha: Rc::new(Cell::new(0.0)),
                    motion: None,
                })
            }
            Err(error) => {
                eprintln!("cursio: could not open the rail: {error:#}");
                None
            }
        }
    }

    /// Where a panel comes from: the edge it is next to, `SLIDE` out of its
    /// place; or its place, where the system cannot move a panel once it is
    /// open (`Native::moves_panels`).
    fn look_at_edge(&self, look: &PanelLook, toward: Side) -> PanelLook {
        edge_start(look, toward, Native::moves_panels())
    }

    /// A window that cannot be moved by the system (a test has none) is
    /// opened again when what it shows needs another size.
    fn outgrown(panel: &Option<Panel>, look: &PanelLook) -> bool {
        panel.as_ref().is_some_and(|panel| {
            let at = panel.at.borrow();
            panel.native.is_none() && (at.frame.w != look.frame.w || at.frame.h != look.frame.h)
        })
    }

    fn place_pill(&mut self, look: PanelLook, ceiling: f64, steps: usize, cx: &mut Context<Shell>) {
        if Self::outgrown(&self.pill, &look) {
            self.close(false, cx);
        }
        if self.pill.is_none() {
            let start = self.look_at_edge(&look, self.side);
            let slot = self.card_slot.clone();
            self.pill = self.open(&start, ceiling, cx, move |state, at, window, cx| {
                // The card is made with the window it is a part of, and is there for the host to type into as soon as a card is open.
                let card = cx.new(|cx| CardView::new(state.clone(), window, cx));
                *slot.borrow_mut() = Some(card.clone());
                cx.new(|cx| Pill::new(state, cx).hosted(at, card))
            });
            // Only a card in a window that the system moves hands over: where nothing moves (a test) the card goes in one frame, as it did.
            let card = self.card_slot.borrow().clone();
            if let Some(card) = card.filter(|_| self.pill.as_ref().is_some_and(|panel| panel.native.is_some())) {
                card.update(cx, |card, _| card.hands_over = true);
            }
            let Some(panel) = &mut self.pill else {
                return;
            };
            Self::glide(panel, look, steps, cx);
            return;
        }
        if let Some(panel) = &mut self.pill {
            Self::glide(panel, look, steps, cx);
        }
    }

    /// Puts the rail at once where a hand takes it, along the edge or to the
    /// other edge, with no gliding: it goes as the hand does, and the card, if
    /// there is one, goes with it.
    pub fn follow(&mut self, at: f64, side: Side, cx: &mut Context<Shell>) {
        self.at = at.clamp(0.0, 1.0);
        self.side = side;
        let (agents, card, peeking) = {
            let state = self.state.read(cx);
            (state.agents.clone(), state.card.clone(), state.peek.is_some())
        };
        self.state.update(cx, |state, cx| {
            if state.side != side {
                state.side = side;
                cx.notify();
            }
        });
        let (area, ceiling) = panel::area(self.scripted);
        let (pill, card_look) = looks(area, side, self.at, &agents, card.as_ref(), self.tucked);
        self.keep_boxes(&pill, card_look.as_ref());
        let look = self.plate_of(area, &pill, card_look.as_ref(), peeking);
        // A window that the system cannot resize (a test has none) is opened again at the size that a pull gives it; one that the system resizes is
        // changed from between two updates (`put_apart`), for it tells GPUI of its new size on the spot.
        if Self::outgrown(&self.pill, &look) {
            self.place_pill(look, ceiling, STEPS, cx);
        } else if self.pill.as_ref().is_some_and(|panel| {
            let at = panel.at.borrow();
            panel.native.is_some() && (at.frame.w != look.frame.w || at.frame.h != look.frame.h)
        }) {
            self.put_apart(look, cx);
        } else {
            Self::put(&mut self.pill, look);
        }
    }

    /// Sets the pill's window where a pull is to have it at once, as `put` does, but for a window that changes its SIZE: the system tells GPUI of a new size
    /// on the spot, and GPUI cannot take that in while the app is in the middle of an update (`macos::native`): the news would be lost and the plate would
    /// be drawn in a window that GPUI still takes for the old size, clipped to it. So a task that does nothing else changes the window, after the update
    /// that asked for it, and the plate is told where it is in the same step. A later look takes the place of one that was not yet given.
    fn put_apart(&mut self, look: PanelLook, cx: &mut Context<Shell>) {
        let Some(panel) = &mut self.pill else {
            return;
        };
        let Some(native) = panel.native.clone() else {
            return;
        };
        panel.target = look.clone();
        let (at, alpha) = (panel.at.clone(), panel.alpha.clone());
        panel.motion = Some(cx.spawn(async move |_, _| {
            native.show(&look);
            native.fade(1.0);
            alpha.set(1.0);
            *at.borrow_mut() = look;
        }));
    }

    /// A hand takes the rail along the edge, or lets go of it: the pill draws the hand that says so (`rail::hand`).
    pub fn carry(&mut self, on: bool, cx: &mut Context<Shell>) {
        if rail::set_carried(on) {
            self.state.update(cx, |_, cx| cx.notify());
        }
    }

    /// Sets a panel where it is to be this instant, and stops what was moving it.
    fn put(panel: &mut Option<Panel>, look: PanelLook) {
        let Some(panel) = panel else {
            return;
        };
        panel.motion = None;
        if let Some(native) = &panel.native {
            native.show(&look);
            native.fade(1.0);
        }
        panel.alpha.set(1.0);
        panel.target = look.clone();
        *panel.at.borrow_mut() = look;
    }

    /// Remembers the boxes the plate is made of: the pill's own window and the card's. The pointer is asked against them, and so is a press that is to
    /// put the card away.
    fn keep_boxes(&mut self, pill: &PanelLook, card: Option<&PanelLook>) {
        self.boxes = Some((pill.frame, card.map(|look| look.frame)));
        self.frames.set(card.map(|look| (pill.frame, look.frame)));
    }

    /// Puts the bubble where it is to be, saying `tip`. The pointer going on from one tile to the next moves the bubble that is up
    /// along and changes what it says: it is not closed for another to be opened, so that there is no gap between the two.
    fn place_tip(&mut self, look: PanelLook, tip: rail::Tip, ceiling: f64, cx: &mut Context<Shell>) {
        if Self::outgrown(&self.tip, &look) {
            self.close_tip(false, cx);
        }
        if self.tip.is_none() {
            // It comes out of the rail, as the card does.
            let start = self.look_at_edge(&look, self.side);
            let said = tip.clone();
            self.tip = self.open(&start, ceiling, cx, move |state, _, _, cx| cx.new(|_| TipView::new(state, said)));
        } else if let Some(view) = self.tip_view() {
            view.update(cx, |view, cx| view.say(tip.clone(), cx));
        }
        self.said = Some(tip);
        if let Some(panel) = &mut self.tip {
            Self::glide(panel, look, STEPS, cx);
        }
    }

    /// Puts the bubble away, if there is one.
    fn close_tip(&mut self, animated: bool, cx: &mut Context<Shell>) {
        self.said = None;
        if self.tip.is_none() {
            return;
        }
        forget_tip_probes();
        let toward = Some(self.side);
        Self::take(self.tip.take(), cx, animated, toward);
    }

    /// Watches for a mouse press outside the pill and the card while a card is
    /// open: a press elsewhere on the screen puts the card away unless a reply
    /// is typed in its field or an answer is being held.
    fn watch_card(&mut self, cx: &mut Context<Shell>) {
        if self.card_watch.is_some() {
            return;
        }
        let Some(view) = self.card_view() else {
            return;
        };
        let scripted = self.scripted;
        let state = self.state.clone();
        let frames = self.frames.clone();
        let mut was_down = panel::button_down(scripted);
        let mut began_inside = was_down;
        self.card_watch = Some(cx.spawn(async move |_, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                let Some((pill, card)) = frames.get() else {
                    break;
                };
                let down = panel::button_down(scripted);
                if !down {
                    was_down = false;
                    began_inside = false;
                    continue;
                }
                let Some(at) = panel::pointer(scripted) else {
                    continue;
                };
                if !was_down {
                    was_down = true;
                    began_inside = in_rail_panels(at, pill, card);
                }
                let close = cx.update(|cx| {
                    let held = state.read(cx).card.as_ref().is_some_and(|c| c.pending.is_some());
                    let typed = view.read(cx).has_reply(cx);
                    if should_close_card_on_press(at, pill, card, typed || held, began_inside) {
                        emit(&state, RailEvent::Close, cx);
                        true
                    } else {
                        false
                    }
                });
                if close {
                    break;
                }
            }
        }));
    }

    /// Brings a panel to where it is to be, with the window moved by the
    /// system between two updates of the app. A panel that is asked to go
    /// where it is already going is left to get there; one that is not yet
    /// fully there fades in on the way. Where motion is not wanted (Reduce
    /// motion) it is there, and whole, in one step (`way`).
    fn glide(panel: &mut Panel, to: PanelLook, steps: usize, cx: &mut Context<Shell>) {
        let first = panel.alpha.get() < 1.0;
        let going = panel.target == to;
        panel.target = to.clone();
        let Some(native) = panel.native.clone() else {
            // No system window to move: a test, which is told where things are.
            *panel.at.borrow_mut() = to;
            panel.alpha.set(1.0);
            return;
        };
        if going && panel.motion.is_some() {
            return;
        }
        let from = panel.at.borrow().clone();
        if from == to && !first {
            return;
        }
        let path = way(&from, &to, steps);
        let (at, alpha) = (panel.at.clone(), panel.alpha.clone());
        let started = alpha.get();
        panel.motion = Some(cx.spawn(async move |_, cx| {
            let count = path.len();
            for (ix, look) in path.into_iter().enumerate() {
                cx.background_executor().timer(STEP).await;
                native.show(&look);
                if started < 1.0 {
                    let now = started + (1.0 - started) * (ix + 1) as f64 / count as f64;
                    native.fade(now);
                    alpha.set(now);
                }
                *at.borrow_mut() = look;
            }
        }));
    }

    fn take(panel: Option<Panel>, cx: &mut Context<Shell>, animated: bool, toward: Option<Side>) {
        let Some(panel) = panel else {
            return;
        };
        let Panel { handle, id, native, at, .. } = panel;
        let done = move |cx: &mut gpui_kit::AsyncApp| {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
            PANELS.with(|panels| panels.borrow_mut().remove(&id));
        };
        match native {
            Some(native) if leaves_moving(animated) => {
                cx.spawn(async move |_, cx| {
                    let from = at.borrow().clone();
                    // It goes the way it came, fading.
                    let push = match toward {
                        Some(Side::Left) => -SLIDE,
                        Some(Side::Right) => SLIDE,
                        None => 0.0,
                    };
                    let to = PanelLook {
                        frame: Frame { x: from.frame.x + push, ..from.frame },
                        shapes: from.shapes.clone(),
                        parts: from.parts,
                    };
                    let steps = panel::glide(&from, &to, 7);
                    let count = steps.len();
                    for (ix, look) in steps.into_iter().enumerate() {
                        cx.background_executor().timer(STEP).await;
                        native.show(&look);
                        native.fade(1.0 - (ix + 1) as f64 / count as f64);
                    }
                    native.forget();
                    done(cx);
                })
                .detach();
            }
            Some(native) => {
                native.forget();
                cx.spawn(async move |_, cx| done(cx)).detach();
            }
            None => {
                cx.spawn(async move |_, cx| done(cx)).detach();
            }
        }
    }

    /// Puts the pill away.
    pub fn close(&mut self, animated: bool, cx: &mut Context<Shell>) {
        forget_pill_probes();
        // No bubble outlives the pill it is beside.
        self.rest.forget();
        self.rest_wake = None;
        self.close_tip(animated, cx);
        let toward = Some(self.side);
        Self::take(self.pill.take(), cx, animated, toward);
    }

    /// The card is put away. It has no window: it is the part of the plate that the plate gives back (the window glides to the pill's size), and what
    /// watches for a press outside it stops.
    fn close_card(&mut self) {
        forget_card_probes();
        self.frames.set(None);
        self.card_watch = None;
    }

    /// The window handles, for a screenshot in a test.
    pub fn pill_handle(&self) -> Option<AnyWindowHandle> {
        self.pill.as_ref().map(|panel| panel.handle)
    }

    /// The window the card is in: the plate's, while a card is open.
    pub fn card_handle(&self) -> Option<AnyWindowHandle> {
        self.card_is_open().then(|| self.pill.as_ref().map(|panel| panel.handle)).flatten()
    }

    /// Whether a card is open on the plate.
    fn card_is_open(&self) -> bool {
        self.pill.is_some() && self.boxes.is_some_and(|(_, card)| card.is_some())
    }

    #[cfg(feature = "offscreen")]
    pub fn tip_handle(&self) -> Option<AnyWindowHandle> {
        self.tip.as_ref().map(|panel| panel.handle)
    }

    /// What the bubble that is up says, and whose tile it is beside.
    pub fn tip_said(&self) -> Option<&rail::Tip> {
        self.said.as_ref()
    }

    fn tip_view(&self) -> Option<Entity<TipView>> {
        self.tip.as_ref()?.view.clone().downcast::<TipView>().ok()
    }

    /// The card's view, for a test to type into.
    pub fn card_view(&self) -> Option<Entity<CardView>> {
        self.card_is_open().then(|| self.card_slot.borrow().clone()).flatten()
    }

    /// The numbers the system knows the windows by.
    #[cfg(not(feature = "offscreen"))]
    pub fn pill_number(&self) -> Option<u32> {
        self.pill.as_ref()?.native.as_ref()?.number()
    }

    #[cfg(not(feature = "offscreen"))]
    pub fn card_number(&self) -> Option<u32> {
        self.card_is_open().then(|| self.pill_number()).flatten()
    }

    /// Where the pill's own window is going to be: the column's box with its margins (or the sliver's window), which is the plate's window while no
    /// card is open.
    pub fn pill_frame(&self) -> Option<Frame> {
        self.boxes.filter(|_| self.pill.is_some()).map(|(pill, _)| pill)
    }

    /// Where the card's box is going to be (the plate's window has it inside).
    pub fn card_frame(&self) -> Option<Frame> {
        self.boxes.and_then(|(_, card)| card)
    }

    pub fn tip_frame(&self) -> Option<Frame> {
        self.tip.as_ref().map(|panel| panel.at.borrow().frame)
    }
}

pub(super) fn card_can_clear(card: &Card) -> bool {
    if card.agent.key.1 == crate::runs_inbox::ENTRY {
        card.runs.iter().any(crate::runs_inbox::Row::can_be_read)
    } else {
        matches!(card.agent.look, Look::Done | Look::Error)
    }
}

/// What the field of a card is for, which is what its placeholder says: a reply to the agent, the person's own answer to a question that asks for words, or nothing yet because the
/// agent asks the person to choose (words are no answer to a choice, `rail::words`, and the card says so before they are written and not after they are sent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FieldFor {
    Reply,
    Own,
    Choice,
}

fn field_for(card: &Card) -> FieldFor {
    if replies::is_own_answer(card) {
        FieldFor::Own
    } else if !rail::words::typed_for(card.menu.as_ref(), None).go() {
        FieldFor::Choice
    } else {
        FieldFor::Reply
    }
}

fn card_can_reply(card: &Card) -> bool {
    card.agent.key.1 != crate::runs_inbox::ENTRY && !rail::tools_of(&card.agent).is_empty() && card.pending.is_none()
}

fn card_enter_reveals(key: &rail::Key, has_text: bool) -> bool {
    key.1 == crate::runs_inbox::ENTRY || !has_text
}

#[cfg(test)]
mod tests {
    use super::*;

    mod calm;
    mod send_disc;
    mod corner_marks;
    mod facts_plan;
    mod key_caps;
    mod one_label;
    mod open_tile;
    mod state_word;
    // Every test of it draws a window.
    #[cfg(feature = "offscreen")]
    mod command_block;
    #[cfg(feature = "offscreen")]
    mod gone_words;
    #[cfg(feature = "offscreen")]
    mod helper_open;
    #[cfg(feature = "offscreen")]
    mod idle_rings;
    #[cfg(feature = "offscreen")]
    mod keys;
    #[cfg(feature = "offscreen")]
    mod facts_line;
    #[cfg(feature = "offscreen")]
    mod quiet_card;
    #[cfg(feature = "offscreen")]
    mod foot_quiet;
    #[cfg(feature = "offscreen")]
    mod lit_plate;
    #[cfg(feature = "offscreen")]
    mod file_drop;
    #[cfg(feature = "offscreen")]
    mod card_hand_over;
    #[cfg(feature = "offscreen")]
    mod tip_key;
    #[cfg(feature = "offscreen")]
    mod peek_view;
    #[cfg(feature = "offscreen")]
    mod sliver_view;
    #[cfg(feature = "offscreen")]
    mod solid_rail;
    #[cfg(feature = "offscreen")]
    mod card_words;
    #[cfg(feature = "offscreen")]
    mod one_row_look;
    #[cfg(feature = "offscreen")]
    mod helpers_one_row;
    #[cfg(feature = "offscreen")]
    mod inside_look;
    #[cfg(feature = "offscreen")]
    mod scene;
    #[cfg(feature = "offscreen")]
    mod reply_kept;
    #[cfg(feature = "offscreen")]
    mod details_view;
    #[cfg(feature = "offscreen")]
    mod answers_view;
    #[cfg(feature = "offscreen")]
    mod card_matrix;
    mod plate_tone;

    fn agent(pane: u32, look: Look) -> Agent {
        rail::reset_slot(&(None, pane));
        Agent {
            key: (None, pane),
            name: "Claude Code".to_string(),
            seat: None,
            place: None,
            look,
            message: None,
            task: None,
            activity: None,
            for_secs: 0,
            guessed: false,
            silence: None,
            subagents: Vec::new(),
            mark: crate::mark::Mark::default(),
            outside: None,
            how: None,
            plan: None,
            gone: None,
        }
    }

    #[test]
    fn a_script_has_no_peek_unless_it_asks_for_one_and_a_persons_window_always_has() {
        assert!(peeks_in(false, false) && peeks_in(false, true), "a person's window peeks");
        assert!(!peeks_in(true, false), "a script's pictures never wait on a peek");
        assert!(peeks_in(true, true), "unless the script says that it wants one");
    }

    fn screen() -> Frame {
        Frame { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 }
    }

    /// The controls that were drawn are known by one table for the whole process: the tests that read it take turns.
    #[cfg(feature = "offscreen")]
    fn one_at_a_time() -> (crate::probe::WindowGuard, std::sync::MutexGuard<'static, ()>) {
        static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let window = crate::probe::lock_window();
        let guard = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        (window, guard)
    }

    /// What the last frame drew of the controls that begin with `rail-`, by name: x, y, width and height in points.
    #[cfg(feature = "offscreen")]
    struct Seen(std::collections::BTreeMap<String, [f32; 4]>);

    #[cfg(feature = "offscreen")]
    impl Seen {
        fn read() -> Seen {
            Seen(
                crate::probe::all()
                    .lines()
                    .filter_map(|line| {
                        let (name, rest) = line.split_once(": ")?;
                        let at: Vec<f32> = rest.split(' ').filter_map(|number| number.parse().ok()).collect();
                        (name.starts_with("rail-") && at.len() == 4).then(|| (name.to_string(), [at[0], at[1], at[2], at[3]]))
                    })
                    .collect(),
            )
        }

        fn has(&self, name: &str) -> bool {
            self.0.contains_key(name)
        }

        fn of(&self, name: &str) -> [f32; 4] {
            *self.0.get(name).unwrap_or_else(|| panic!("{name} was not drawn; drawn: {:?}", self.0.keys().collect::<Vec<_>>()))
        }
    }

    #[cfg(feature = "offscreen")]
    fn right(at: [f32; 4]) -> f32 {
        at[0] + at[2]
    }

    #[cfg(feature = "offscreen")]
    fn bottom(at: [f32; 4]) -> f32 {
        at[1] + at[3]
    }

    /// Whether a measure is what was counted: the table has whole points, and a sum of them is off by one.
    #[cfg(feature = "offscreen")]
    fn is(got: f32, want: f64) -> bool {
        (f64::from(got) - want).abs() <= 1.5
    }

    /// Draws the window until it has drawn every one of `wanted` (another test that sweeps the table takes what was drawn
    /// away), and says what was drawn.
    #[cfg(feature = "offscreen")]
    fn drawn(window: &mut Window, cx: &mut App, wanted: &[&str]) -> Seen {
        use gpui_kit::test::TestWindowExt as _;
        for _ in 0..8 {
            window.render_frame(cx);
            let seen = Seen::read();
            if wanted.iter().all(|name| seen.has(name)) {
                return seen;
            }
        }
        Seen::read()
    }

    #[cfg(feature = "offscreen")]
    fn plain_card(agent: Agent) -> Card {
        Card { agent, menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Default::default() }
    }

    /// Cards that hold different things: nothing; a few words; work, with its limits and a long place; a question; a plain
    /// shell; and an agent that has no pane.
    #[cfg(feature = "offscreen")]
    fn cards() -> Vec<(&'static str, Card)> {
        let mut said = plain_card(agent(2, Look::Done));
        said.agent.message = Some("All the tests pass and the branch is ready to merge.".into());
        said.tail = vec!["$ cargo test".into(), "ok".into()];

        let mut busy = plain_card(
            Agent {
                place: Some("/Users/me/a-folder-with-a-very-long-name-for-a-project".into()),
                task: Some("Fix the build".into()),
                activity: Some("Ran cargo test".into()),
                for_secs: 4 * 3600 + 39 * 60,
                ..agent(3, Look::Working)
            }
            .with_cost_usd(0.04)
            .with_last_reply("Moved the sort into rail.rs\nThe unit tests are green"),
        );
        busy.tail = vec!["noise of a screen".into()];

        let mut asking = plain_card(Agent { message: Some("Do you want to proceed?".into()), ..agent(4, Look::Waiting) });
        asking.menu = Some(crate::menu::Menu {
            kind: crate::menu::Kind::List,
            question: Some("Do you want to proceed?".into()),
            options: vec!["Yes".into(), "Yes, always".into(), "No".into()],
            cursor: Some(0),
            more: false,
        });
        asking.tail = vec!["1. Yes".into(), "2. Yes, always".into(), "3. No".into()];

        let mut shell = plain_card(Agent { name: "zsh".into(), ..agent(5, Look::Idle) });
        shell.tail = vec!["$ ls".into(), "Cargo.toml".into(), "src".into()];

        let outside = plain_card(Agent {
            outside: Some(rail::Outside { host: "iTerm".into(), cwd: None, resume: None, quiet_secs: None }),
            ..agent(6, Look::Idle)
        });
        vec![
            ("nothing to say", plain_card(agent(1, Look::Idle))),
            ("said", said),
            ("busy", busy),
            ("asking", asking),
            ("shell", shell),
            ("outside", outside),
        ]
    }

    // Mended to the NEW fact (build275, one plate on the edge): the plate has no glass behind it (no glass can be cut to its shape, and the floating tone it is drawn in is
    // solid: `rail::plate_tests`), so the looks of the rail have no shape; the window is the column and a margin on three sides, none at the edge, and the plate's parts say
    // where the column is in it (this was one glass shape with the card's corner that filled the window but for its margins).
    #[test]
    fn the_plate_has_no_glass_and_its_window_is_the_column_and_a_margin_on_three_sides() {
        for side in [Side::Left, Side::Right] {
            for n in [0, 1, 3, 5, 8, 30] {
                let agents: Vec<Agent> = (0..n).map(|ix| agent(ix as u32, Look::Working)).collect();
                let (pill, card) = looks(screen(), side, rail::MIDDLE, &agents, None, false);
                assert!(card.is_none());
                assert!(pill.shapes.is_empty(), "{side:?} {n}: {:?}", pill.shapes);
                let plate = plate_look(&pill, None, side, false, None);
                assert!(plate.shapes.is_empty(), "{side:?} {n}: {:?}", plate.shapes);
                let parts = plate.parts.expect("the plate says where its parts are");
                // Nothing is above it: the window is its height and the margin above and below, and the margin on the inner side only.
                assert_eq!((plate.frame.w, plate.frame.h), (PILL_WIDTH + PAD, rail::pill_height(n) + 2.0 * PAD), "{side:?} {n}");
                assert_eq!((parts.column.w, parts.column.h), (PILL_WIDTH, rail::pill_height(n)), "{side:?} {n}");
                assert_eq!(parts.column.y, PAD, "{side:?} {n}");
                assert_eq!(parts.column.x, if side == Side::Left { 0.0 } else { PAD }, "{side:?} {n}: against the edge");
                assert_eq!(parts.card.w, 0.0, "{side:?} {n}: no card, no room for one");
            }
        }
    }

    // Mended to the NEW fact (build276): the rail at rest is the sliver, 8 points wide and 126 tall whatever the agents are. It has no glass either, and no parts: it is drawn by its
    // own view, and is its own look.
    #[test]
    fn the_sliver_has_no_glass_and_no_plate_and_its_window_has_no_margin_at_the_edge() {
        for agents in [vec![agent(1, Look::Working), agent(2, Look::Idle)], vec![agent(1, Look::Waiting)], Vec::new()] {
            for side in [Side::Left, Side::Right] {
                let (sliver, card) = looks(screen(), side, rail::MIDDLE, &agents, None, true);
                assert!(card.is_none(), "{side:?}");
                assert!(sliver.shapes.is_empty(), "{side:?}: {:?}", sliver.shapes);
                assert_eq!(plate_look(&sliver, None, side, true, None), sliver, "{side:?}: the sliver is not drawn as a plate");
                assert!(sliver.parts.is_none(), "{side:?}");
                assert_eq!((sliver.frame.w, sliver.frame.h), rail::sliver_size(), "{side:?}");
            }
        }
    }

    // Mended to the NEW fact (build275): there are no shapes to run from one to the other (the glass ran from the pill to the sliver's shape, shape to shape); what is left of it is that
    // they stay level with each other in the middle of the edge, so that the window shrinks towards the middle.
    #[test]
    fn the_pill_and_the_sliver_are_level_with_each_other_in_the_middle_of_the_edge() {
        let agents = [agent(1, Look::Working), agent(2, Look::Waiting), agent(3, Look::Idle)];
        for side in [Side::Left, Side::Right] {
            let (pill, _) = looks(screen(), side, rail::MIDDLE, &agents, None, false);
            let (sliver, _) = looks(screen(), side, rail::MIDDLE, &agents, None, true);
            assert!((pill.frame.y + pill.frame.h / 2.0 - (sliver.frame.y + sliver.frame.h / 2.0)).abs() < 0.01, "{side:?}");
        }
    }

    // build275, the pull: a plate that a hand pulls is stretched toward the screen and has its bell in the same window, which grows on its inner side to hold both while the column
    // stays where it was on the screen; a sliver is no plate, and a hand cannot pull it.
    #[test]
    fn a_plate_that_is_pulled_has_a_window_that_holds_it_stretched_with_its_bell_and_the_sliver_is_not_pulled() {
        let agents = [agent(1, Look::Working), agent(2, Look::Idle)];
        for side in [Side::Left, Side::Right] {
            let (pill, _) = looks(screen(), side, rail::MIDDLE, &agents, None, false);
            let rest = plate_look(&pill, None, side, false, None);
            let pull = rail::pull::Pull { travel: 90.0, level: pill.frame.y + pill.frame.h / 2.0 };
            let pulled = plate_look(&pill, None, side, false, Some(pull));
            assert!((pulled.frame.w - (rest.frame.w + 90.0)).abs() < 1e-9, "{side:?}: {:?} then {:?}", rest.frame, pulled.frame);
            assert_eq!((pulled.frame.y, pulled.frame.h), (rest.frame.y, rest.frame.h), "{side:?}");
            let (before, after) = (rest.parts.expect("parts at rest"), pulled.parts.expect("parts pulled"));
            assert!(before.bell.is_none() && after.bell.is_some(), "{side:?}: the bell comes with the pull");
            // The column is where it was on the screen: against the edge, which is the window's edge on that side.
            match side {
                Side::Left => assert_eq!((pulled.frame.x, after.column.x), (rest.frame.x, before.column.x), "{side:?}"),
                Side::Right => assert_eq!(pulled.frame.x + pulled.frame.w, rest.frame.x + rest.frame.w, "{side:?}"),
            }
            let (sliver, _) = looks(screen(), side, rail::MIDDLE, &agents, None, true);
            assert_eq!(plate_look(&sliver, None, side, true, Some(pull)), sliver, "{side:?}: the sliver is not pulled");
        }
    }

    #[test]
    fn a_card_is_level_with_its_circle_in_the_pill_that_has_no_button_above_it() {
        let agents = [agent(1, Look::Working), agent(2, Look::Waiting)];
        let asked = Card { agent: agents[1].clone(), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Default::default() };
        let (pill, card) = looks(screen(), Side::Right, rail::MIDDLE, &agents, Some(&asked), false);
        let card = card.expect("the card of an agent that is in the pill");
        let centre = pill.frame.y + pill.frame.h - (PAD + PILL_PAD + DOT + rail::DOT_GAP + DOT / 2.0);
        assert_eq!(rail::dot_level(pill.frame, 1), centre);
        // In the middle of a tall screen nothing holds the card back: its middle is on the tile's.
        assert!((card.frame.y + card.frame.h / 2.0 - centre).abs() < 1.0, "{:?} {centre}", card.frame);
    }

    #[test]
    fn a_panel_the_system_will_move_opens_a_little_out_and_one_it_cannot_move_opens_in_its_place() {
        let agents = [agent(1, Look::Working)];
        for side in [Side::Left, Side::Right] {
            let (pill, _) = looks(screen(), side, rail::MIDDLE, &agents, None, false);
            let pill = plate_look(&pill, None, side, false, None);
            let push = if side == Side::Right { SLIDE } else { -SLIDE };
            let out = edge_start(&pill, side, true);
            assert_eq!(out.frame, Frame { x: pill.frame.x + push, ..pill.frame }, "{side:?}");
            // Mended to the NEW fact (build275): what goes with the window is the plate's parts, which are measured in it (the glass went with it).
            assert_eq!((out.shapes, out.parts), (pill.shapes.clone(), pill.parts), "{side:?}: the plate goes with the window");
            // Nothing slides it in where the system has no hand on it: it is where it is to stay from the first.
            assert_eq!(edge_start(&pill, side, false), pill, "{side:?}");
        }
    }

    #[test]
    fn the_rail_and_its_card_keep_to_the_free_part_of_a_windows_monitor_at_every_scale_and_taskbar() {
        use crate::windows::{Monitor, Rect, area_of, pixels_per_point};
        let rect = |left, top, right, bottom| Rect { left, top, right, bottom };
        // As the system tells of them: the whole monitor, the free part of it (the taskbar is the difference), and the dots per inch.
        let monitors = [
            ("100 percent, taskbar at the bottom", Monitor { whole: rect(0, 0, 1920, 1080), work: rect(0, 0, 1920, 1040), dpi: 96 }),
            ("125 percent, taskbar at the top", Monitor { whole: rect(0, 0, 1920, 1200), work: rect(0, 48, 1920, 1200), dpi: 120 }),
            ("150 percent, taskbar at the left", Monitor { whole: rect(0, 0, 3840, 2160), work: rect(96, 0, 3840, 2160), dpi: 144 }),
            ("200 percent, taskbar at the right", Monitor { whole: rect(0, 0, 3840, 2160), work: rect(0, 0, 3648, 2160), dpi: 192 }),
            ("125 percent, taskbar at the bottom", Monitor { whole: rect(0, 0, 1920, 1200), work: rect(0, 0, 1920, 1152), dpi: 120 }),
        ];
        let agents = [agent(1, Look::Working), agent(2, Look::Waiting)];
        let asked = Card { agent: agents[1].clone(), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Default::default() };
        for (what, monitor) in monitors {
            let (area, ceiling) = area_of(&monitor);
            let area = Frame::from(area);
            let scale = pixels_per_point(monitor.dpi);
            for side in [Side::Left, Side::Right] {
                let (pill, card) = looks(area, side, rail::MIDDLE, &agents, Some(&asked), false);
                assert!(card.is_some(), "the card of an agent that is in the pill");
                // Mended to the NEW fact (build275, one plate on the edge): the pill and the card are one window with one plate in it, so it is the plate's body that is laid on the pixels of the
                // monitor, and it touches the edge of the free part that it is next to (it was a glass shape in each of two windows, the pill `EDGE` points from the edge).
                let plate = plate_look(&pill, card.as_ref(), side, false, None);
                let body = plate.parts.expect("the plate says where its parts are").body();
                // The window as GPUI is asked to open it, and the pixels of the monitor that the plate in it is on.
                let Some(gpui_kit::WindowBounds::Windowed(bounds)) = panel::options(plate.frame, ceiling, false).window_bounds else {
                    panic!("{what} {side:?}: a window");
                };
                let (x, y) = (f64::from(f32::from(bounds.origin.x)) + body.x, f64::from(f32::from(bounds.origin.y)) + body.y);
                let (left, top, right, bottom) = (x * scale, y * scale, (x + body.w) * scale, (y + body.h) * scale);
                let work = monitor.work;
                assert!(
                    left >= f64::from(work.left) - 0.01
                        && right <= f64::from(work.right) + 0.01
                        && top >= f64::from(work.top) - 0.01
                        && bottom <= f64::from(work.bottom) + 0.01,
                    "{what}, {side:?}: the plate is at {left},{top} to {right},{bottom} pixels, and the free part is {work:?}"
                );
                // The plate touches the edge of the free part that it is next to: no air between.
                let gap = match side {
                    Side::Left => left - f64::from(work.left),
                    Side::Right => f64::from(work.right) - right,
                };
                assert!(gap.abs() < 0.01, "{what}, {side:?}: {gap} pixels from the edge");
            }
        }
    }

    #[test]
    fn schedules_card_can_clear_and_enter_reveals_ignoring_reply_field() {
        let mut schedules = Card {
            agent: Agent { key: (None, crate::runs_inbox::ENTRY), look: Look::Waiting, ..agent(crate::runs_inbox::ENTRY, Look::Waiting) },
            menu: None,
            tail: Vec::new(),
            pending: None,
            runs: vec![
                crate::runs_inbox::Row {
                    machine: None,
                    run: 1,
                    title: "Nightly".into(),
                    status: crate::runs::Status::NeedsYou,
                    reason: "Needs approval".into(),
                    when: "1m ago".into(),
                    seats: Vec::new(),
                },
                crate::runs_inbox::Row {
                    machine: None,
                    run: 2,
                    title: "Lint".into(),
                    status: crate::runs::Status::Done,
                    reason: "All clean".into(),
                    when: "2m ago".into(),
                    seats: Vec::new(),
                },
            ],
            stack: Default::default(),
        };
        assert!(card_can_clear(&schedules), "Schedules card with a finished run alongside NeedsYou can mark all read");
        schedules.runs.retain(|row| !row.can_be_read());
        assert!(!card_can_clear(&schedules), "Schedules card with only NeedsYou has nothing to mark read");

        assert!(card_enter_reveals(&schedules.agent.key, true), "Enter on Schedules card reveals even if reply field has text");
        assert!(!card_enter_reveals(&(None, 1), true), "Enter on an agent card sends reply text when field is non-empty");
        assert!(card_enter_reveals(&(None, 1), false), "Enter on an agent card reveals when field is empty");
    }

    #[test]
    fn limit_tone_warns_when_over_pace_or_nearly_full() {
        let theme = Theme::new(crate::theme::Appearance::Dark);
        let part = |percent: u32, pace: crate::limits::Pace| crate::limits::Part {
            percent,
            fill: percent as f32 / 100.0,
            pace,
            resets_in: "2h".to_string(),
            at: "23:00".to_string(),
        };
        assert_eq!(limit_tone(&part(39, crate::limits::Pace::On), &theme), theme.ok);
        assert_eq!(limit_tone(&part(39, crate::limits::Pace::Over), &theme), theme.warn);
        assert_eq!(limit_tone(&part(80, crate::limits::Pace::Under), &theme), theme.warn);
        assert_eq!(limit_tone(&part(92, crate::limits::Pace::On), &theme), theme.danger);
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn card_renders_pin_mute_controls_last_reply_and_cost_badge_and_toggles_via_rail_event(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt as _;
        let _turn = one_at_a_time();
        rail::clear_slot_controls();
        let theme = Theme::new(crate::theme::Appearance::Dark);
        let first = agent(1, Look::Working);
        let second = agent(2, Look::Idle)
            .with_cost_usd(0.04)
            .with_last_reply("Refactored rail sorting\nAll unit tests green");
        let card = Card {
            agent: second.clone(),
            menu: None,
            tail: Vec::new(),
            pending: None,
            runs: Vec::new(),
            stack: Default::default(),
        };
        let state = cx.new(|_| RailState {
            theme,
            mono: "Menlo".into(),
            agents: vec![first.clone(), second.clone()],
            card: Some(card),
            side: Side::Right,
            tucked: false,
            peek: None,
        });
        let events: Rc<RefCell<Vec<RailEvent>>> = Rc::new(RefCell::new(Vec::new()));
        let handle = cx.update(|cx| {
            gpui_kit::init(cx);
            let events = events.clone();
            cx.subscribe(&state, move |_, ev: &RailEvent, _| {
                events.borrow_mut().push(ev.clone());
            })
            .detach();
            let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| CardView::new(state.clone(), window, cx))
            })
            .expect("a window");
            handle
        });

        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(360.0), px(400.0)));
            crate::probe::forget_named("rail-");
            window.render_frame(cx);
            assert!(crate::probe::centre("rail-card-pin").is_some(), "expected rail-card-pin control");
            assert!(crate::probe::centre("rail-card-mute").is_some(), "expected rail-card-mute control");
            // MENDED to the new fact (build167_surfaces_strip_and_rail_card, s5, then the card that is about the answer): the session cost was a black chip named `rail-card-cost` in the
            // strip of the limits, then a word of the one quiet line under the head (`rail-card-facts`); it is a line of the details now, behind the row that opens them, and this agent
            // has no place to say, so it has no line under its head.
            assert!(crate::probe::centre("rail-card-details").is_some(), "expected the row of the details");
            assert!(crate::probe::centre("rail-card-facts").is_none(), "no place and no time: no line under the head");
            assert!(crate::probe::centre("rail-card-cost").is_none(), "the cost chip is gone");
            assert!(crate::probe::centre("rail-card-last-reply").is_some(), "expected rail-card-last-reply control");

            // Toggle pin via RailState and verify slot ordering updates (Pinned Idle moves before unpinned Working).
            state.update(cx, |state, cx| {
                assert!(state.toggle_pin(&(None, 2)));
                cx.emit(RailEvent::Step(0));
            });
            window.render_frame(cx);
            {
                let s = state.read(cx);
                assert!(s.is_pinned(&(None, 2)));
                let order: Vec<u32> = s.agents.iter().map(|a| a.key.1).collect();
                assert_eq!(order, vec![2, 1], "pinned slot 2 should sort before working slot 1");
            }

            // Toggle mute via RailState and verify muted slot moves to the end.
            state.update(cx, |state, cx| {
                assert!(state.toggle_mute(&(None, 2)));
                cx.emit(RailEvent::Step(0));
            });
            window.render_frame(cx);
            {
                let s = state.read(cx);
                assert!(s.is_muted(&(None, 2)));
                let order: Vec<u32> = s.agents.iter().map(|a| a.key.1).collect();
                assert_eq!(order, vec![1, 2], "muted slot 2 should sort last");
            }
        })
        .unwrap();
        assert!(!events.borrow().is_empty(), "expected RailEvent emissions on pin/mute toggle");
        rail::clear_slot_controls();
    }

    #[test]
    fn the_bell_of_the_mute_button_is_in_the_bundle() {
        use gpui_kit::AssetSource as _;
        let bell = crate::assets::Assets.load(BELL).unwrap().expect("the kit's bell");
        assert!(std::str::from_utf8(&bell).unwrap().contains("stroke=\"currentColor\""));
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_card_is_one_surface_as_tall_as_it_was_counted_and_its_composer_holds_its_keys(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt as _;
        let _turn = one_at_a_time();
        rail::clear_slot_controls();
        let cards = cards();
        let state = cx.new(|_| RailState {
            theme: Theme::new(crate::theme::Appearance::Dark),
            mono: "Menlo".into(),
            agents: vec![cards[0].1.agent.clone()],
            card: None,
            side: Side::Right,
            tucked: false,
            peek: None,
        });
        let handle = cx.update(|cx| {
            gpui_kit::init(cx);
            let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| CardView::new(state.clone(), window, cx))
            })
            .expect("a window");
            handle
        });
        for (name, card) in &cards {
            let height = rail::card_height(card);
            state.update(cx, |state, cx| {
                state.agents = vec![card.agent.clone()];
                state.card = Some(card.clone());
                cx.notify();
            });
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(height as f32)));
                window.bounds_changed(cx);
                crate::probe::forget_named("rail-");
                window.render_frame(cx);
                let seen = drawn(window, cx, &["rail-card", "rail-card-title", "rail-card-state", "rail-card-close"]);
                let blocks = rail::blocks_of(card, rail::limits_told(&card.agent));
                let tools = rail::tools_of(&card.agent);

                // One surface: the window less the margins round it, and as tall as the card was counted.
                let surface = seen.of("rail-card");
                assert!(is(surface[0], PAD) && is(surface[1], PAD), "{name}: {surface:?}");
                assert!(
                    is(surface[2], CARD_WIDTH - 2.0 * PAD) && is(surface[3], height - 2.0 * PAD),
                    "{name}: {surface:?} for {height}"
                );
                let inner_bottom = bottom(surface) - INSET as f32;

                // The head is not crowded: the title has all the room up to the word of how it stands and the gap before it, because the
                // tools that nobody asked for lie over its end and take none, and they follow one another from there to the
                // close button, with the long place of one of the cards cut short and not pushed on.
                // MENDED to the new fact (design21_rail_card_calm): the head is ONE line, the title then the state (a dot and one word) at the right
                // and then the way out, a gap of the ladder (`SM`) between each; the title ended a gap of 10 before the close button when nothing stood between them.
                let (title, pin, mute, close) =
                    (seen.of("rail-card-title"), seen.of("rail-card-pin"), seen.of("rail-card-mute"), seen.of("rail-card-close"));
                let state_word = seen.of("rail-card-state");
                assert!(is(right(title), f64::from(state_word[0]) - design::SM as f64), "{name}: {title:?} {state_word:?}");
                assert!(is(right(state_word), f64::from(close[0]) - design::SM as f64), "{name}: {state_word:?} {close:?}");
                assert!(
                    pin[0] > title[0] && right(pin) <= mute[0] + 1.0 && right(mute) <= close[0] + 1.0,
                    "{name}: {title:?} {pin:?} {mute:?} {close:?}"
                );
                assert!(is(right(close), f64::from(right(surface)) - INSET), "{name}: {close:?} in {surface:?}");

                // The body is what the blocks add up to, under the head and the room that parts them (no hairline but the head's own rule), or it is not there.
                if blocks.is_empty() {
                    assert!(!seen.has("rail-card-body"), "{name}");
                } else {
                    let (body, column) = (seen.of("rail-card-body"), seen.of("rail-card-blocks"));
                    let counted = rail::body_height(&blocks, card);
                    assert!(is(body[3], counted), "{name}: {body:?} for {counted}");
                    assert!(is(column[3], counted - rail::BODY_SLACK), "{name}: {column:?} for {counted}");
                    assert!(bottom(column) <= bottom(body) + 1.0, "{name}: {column:?} outgrows {body:?}");
                    // MENDED to the new fact (build_rail_card_inside_one_look): the room under the head is `BLOCK`, the one gap between blocks (it was `PART`, 12).
                    let top = f64::from(surface[1]) + INSET + rail::head_height(&card.agent) + rail::BLOCK;
                    assert!(is(body[1], top), "{name}: {body:?} should begin at {top}");
                }

                // The composer: the capsule, with the send inside it, and the foot under it, which holds the buttons that are words in order.
                if tools.is_empty() {
                    assert!(!seen.has("rail-reply") && !seen.has("rail-send"), "{name}");
                    assert!(seen.has("rail-forget"), "{name}");
                    assert!(bottom(seen.of("rail-forget")) <= inner_bottom + 1.0, "{name}");
                } else {
                    let reply = seen.of("rail-reply");
                    assert!(is(reply[3], REPLY), "{name}: {reply:?}");
                    // MENDED to the new fact (design58_rail_modern_look): the foot, a row of `FOOTER` high, stands under the field a gap of `FOOT_GAP` from it, where a line of
                    // keys 14 high stood.
                    assert!(
                        is(bottom(reply), f64::from(inner_bottom) - FOOT_GAP - FOOTER),
                        "{name}: {reply:?} in {surface:?}"
                    );
                    // MENDED to the new fact (design21_rail_card_calm, then design58_rail_modern_look): the send is the ONE thing inside the field, at its right end; Open and then
                    // the stop or the seen are buttons with words in the FOOT under the field, in this order, and the last of them ends at the card's inside edge.
                    let send = seen.of("rail-send");
                    assert!(
                        send[0] >= reply[0] - 1.0 && right(send) <= right(reply) + 1.0 && send[1] >= reply[1] - 1.0 && bottom(send) <= bottom(reply) + 1.0,
                        "{name}: Send {send:?} in {reply:?}"
                    );
                    let mut edge = surface[0] + INSET as f32;
                    for tool in tools.iter().filter(|tool| **tool != Tool::Send) {
                        let at = seen.of(&format!("rail-{}", tool.name()));
                        assert!(
                            at[0] >= edge - 1.0 && at[1] >= bottom(reply) + FOOT_GAP as f32 - 1.0 && bottom(at) <= inner_bottom + 1.0,
                            "{name}: {tool:?} {at:?} in the foot under {reply:?}"
                        );
                        // MENDED to the new fact (build_rail_card_inside_one_look): a button of the foot is the quiet picture of a row's button (`agent_row::BUTTON`), in the middle of the
                        // foot's height, where it was a box `FOOTER` high. Then the card that is about the answer: Open has its words (`Open Thread`), so it is as high as the others and as
                        // wide as its words need.
                        assert!(is(at[3], f64::from(crate::agent_row::BUTTON)), "{name}: {tool:?} is as high as the row's button: {at:?}");
                        assert!(
                            if *tool == Tool::Open { at[2] >= crate::agent_row::BUTTON } else { is(at[2], f64::from(crate::agent_row::BUTTON)) },
                            "{name}: {tool:?} is a picture of the row's button size, and Open has its words as well: {at:?}"
                        );
                        assert!(is(at[1] + at[3] / 2.0 - (bottom(reply) + FOOT_GAP as f32 + FOOTER as f32 / 2.0), 0.0), "{name}: {tool:?} is in the middle of the foot: {at:?}");
                        edge = right(at);
                    }
                    // The key of `Seen` is a cap after its picture, so the last thing of the foot is that cap where the card has one, and the last button where it has not.
                    if seen.has("rail-seen-key") {
                        let cap = seen.of("rail-seen-key");
                        assert!(cap[0] >= edge - 0.5, "{name}: the cap of Seen is after its button: {cap:?} after {edge}");
                        edge = right(cap);
                    }
                    assert!(is(edge, f64::from(right(surface)) - INSET), "{name}: the last of the foot ends at the card's inside edge {edge} in {surface:?}");
                    assert_eq!(tools.last(), Some(&Tool::Send), "{name}");
                    for tool in [Tool::Stop, Tool::Seen] {
                        assert_eq!(seen.has(&format!("rail-{}", tool.name())), tools.contains(&tool), "{name}: {tool:?}");
                    }
                }

                // What the card says is the agent's own words and its limits, as prose: the lines of a screen are there for
                // a plain shell and for nothing else.
                assert_eq!(seen.has("rail-card-screen"), *name == "shell", "{name}");
                assert_eq!(seen.has("rail-card-said"), *name == "said", "{name}");
                assert_eq!(seen.has("rail-card-last-reply"), *name == "busy", "{name}");
                // MENDED to the new fact (build167, s5; design21_rail_card_calm; then the card that is about the answer): the line under the head is where the agent is and for how long,
                // on every card that has a place or a time to say; the model and the cost are no part of it (`rail::place_line`), and the chip the cost was is gone from every card.
                assert_eq!(seen.has("rail-card-facts"), rail::place_line(&card.agent).is_some(), "{name}");
                assert!(!seen.has("rail-card-cost"), "{name}");
            })
            .unwrap();
        }
        rail::clear_slot_controls();
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn a_circle_has_nothing_under_it_and_the_next_one_is_a_gap_away(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt as _;
        let _turn = one_at_a_time();
        rail::clear_slot_controls();
        // Three of one program, at work in three places: what tells them apart is in the bubble, and not under the tiles.
        let at = |pane: u32, place: &str| Agent { place: Some(place.into()), for_secs: 600, ..agent(pane, Look::Working) };
        let agents = vec![at(1, "/Users/me/api"), at(2, "/Users/me/web"), at(3, "/Users/me/tmp")];
        let state = cx.new(|_| RailState {
            theme: Theme::new(crate::theme::Appearance::Dark),
            mono: "Menlo".into(),
            agents: agents.clone(),
            card: None,
            side: Side::Right,
            tucked: false,
            peek: None,
        });
        let handle = cx.update(|cx| {
            gpui_kit::init(cx);
            let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| {
                cx.new(|cx| Pill::new(state.clone(), cx))
            })
            .expect("a window");
            handle
        });
        let in_pill = |count: usize, cx: &mut gpui_kit::TestAppContext| {
            cx.update_window(handle, |_, window, cx| {
                let (w, h) = rail::rail_size(count);
                window.resize(gpui_kit::size(px(w as f32), px(h as f32)));
                window.bounds_changed(cx);
                crate::probe::forget_named("rail-");
                window.render_frame(cx);
                drawn(window, cx, &["rail-slot-1"])
            })
            .unwrap()
        };
        let seen = in_pill(3, cx);
        for ix in 0..3usize {
            let slot = seen.of(&format!("rail-slot-{}", ix + 1));
            // The slots are one pitch apart, the first of them under the padding of the pill, and each is its tile and no more.
            assert!(is(slot[1], PAD + PILL_PAD + ix as f64 * (DOT + rail::DOT_GAP)), "{ix}: {slot:?}");
            assert!(is(slot[3], DOT), "{ix}: {slot:?}");
            if ix < 2 {
                let next = seen.of(&format!("rail-slot-{}", ix + 2));
                assert!(is(next[1] - bottom(slot), rail::DOT_GAP), "{ix}: {slot:?} then {next:?}");
            } else {
                // Under the last, the padding of the pill is what is left.
                assert!(is(bottom(slot) + PILL_PAD as f32 - PAD as f32, rail::pill_height(3)), "{ix}: {slot:?}");
            }
        }
        // The pill draws its three tiles and nothing else that has a name: no words stand under them.
        assert_eq!(seen.0.keys().collect::<Vec<_>>(), ["rail-slot-1", "rail-slot-2", "rail-slot-3"]);
        // One that is alone is the same, a tile and the padding.
        state.update(cx, |state, cx| {
            state.agents = vec![agents[0].clone()];
            cx.notify();
        });
        let seen = in_pill(1, cx);
        assert!(is(seen.of("rail-slot-1")[3], DOT), "{:?}", seen.0.keys().collect::<Vec<_>>());
        // With more than there are seats for, the chip that says how many more is the last slot: a tile's size, with no word under it.
        state.update(cx, |state, cx| {
            state.agents = (1..=9).map(|pane| at(pane, "/Users/me/api")).collect();
            cx.notify();
        });
        let seen = in_pill(9, cx);
        let (shown, more) = rail::seats(9);
        let chip = seen.of("rail-more");
        assert!(is(chip[3], DOT) && is(chip[2], DOT), "{chip:?}");
        assert!(is(chip[1], PAD + PILL_PAD + shown as f64 * (DOT + rail::DOT_GAP)), "{chip:?}");
        assert!(is(bottom(chip) + PILL_PAD as f32 - PAD as f32, rail::pill_height(9)), "{chip:?} for {more} more");
        rail::clear_slot_controls();
    }

    /// The pointer moved to `at` (the window's points) and a frame was drawn for it, as a hand makes it.
    #[cfg(feature = "offscreen")]
    fn move_to(window: &mut Window, cx: &mut App, at: (f32, f32)) {
        use gpui_kit::test::TestWindowExt as _;
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent {
                position: gpui_kit::point(px(at.0), px(at.1)),
                pressed_button: None,
                modifiers: Default::default(),
            }),
            cx,
        );
        window.render_frame(cx);
    }

    /// What was said of where the pointer is among the tiles, in order: the place of the tile and whether it came onto it.
    #[cfg(feature = "offscreen")]
    fn overs(events: &Rc<RefCell<Vec<RailEvent>>>) -> Vec<(usize, bool)> {
        events
            .borrow()
            .iter()
            .filter_map(|event| match event {
                RailEvent::Over(slot, on) => Some((*slot, *on)),
                _ => None,
            })
            .collect()
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn a_circle_says_when_the_pointer_comes_onto_it_and_goes_off_it_and_a_click_on_it_still_picks_it(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt as _;
        let _turn = one_at_a_time();
        rail::clear_slot_controls();
        let agents = vec![agent(1, Look::Working), agent(2, Look::Idle), agent(3, Look::Done)];
        let state = cx.new(|_| RailState {
            theme: Theme::new(crate::theme::Appearance::Dark),
            mono: "Menlo".into(),
            agents: agents.clone(),
            card: None,
            side: Side::Right,
            tucked: false,
            peek: None,
        });
        let events: Rc<RefCell<Vec<RailEvent>>> = Rc::new(RefCell::new(Vec::new()));
        let handle = cx.update(|cx| {
            gpui_kit::init(cx);
            let events = events.clone();
            cx.subscribe(&state, move |_, event: &RailEvent, _| events.borrow_mut().push(event.clone())).detach();
            let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| {
                cx.new(|cx| Pill::new(state.clone(), cx))
            })
            .expect("a window");
            handle
        });
        let seen = cx
            .update_window(handle, |_, window, cx| {
                let (w, h) = rail::rail_size(3);
                window.resize(gpui_kit::size(px(w as f32), px(h as f32)));
                window.bounds_changed(cx);
                crate::probe::forget_named("rail-");
                window.render_frame(cx);
                drawn(window, cx, &["rail-slot-1", "rail-slot-2", "rail-slot-3"])
            })
            .unwrap();
        let middle = |name: &str| {
            let at = seen.of(name);
            (at[0] + at[2] / 2.0, at[1] + at[3] / 2.0)
        };
        // What is emitted reaches whoever listens when the update is over, so each step is an update of its own.
        let point = |cx: &mut gpui_kit::TestAppContext, at: (f32, f32)| {
            cx.update_window(handle, |_, window, cx| move_to(window, cx, at)).unwrap();
        };
        // Onto a tile: it is said once, and a move within it says nothing more.
        point(cx, middle("rail-slot-1"));
        assert_eq!(overs(&events), [(0, true)]);
        point(cx, (middle("rail-slot-1").0, middle("rail-slot-1").1 + 3.0));
        assert_eq!(overs(&events), [(0, true)]);
        // Off the tiles, onto the margin of the window: it is said that it went off.
        point(cx, (2.0, 2.0));
        assert_eq!(overs(&events), [(0, true), (0, false)]);
        // From one tile to the next: the first is left, the second is come onto, and nothing else is said.
        events.borrow_mut().clear();
        point(cx, middle("rail-slot-1"));
        point(cx, middle("rail-slot-2"));
        let said = overs(&events);
        assert!(said.len() == 3 && said.contains(&(0, false)) && said.contains(&(1, true)), "{said:?}");
        // A click on a tile is the tile's: it picks it, whether or not what it says is up.
        events.borrow_mut().clear();
        cx.update_window(handle, |_, window, cx| click(window, cx, "rail-slot-3")).unwrap();
        assert!(
            events.borrow().iter().any(|event| matches!(event, RailEvent::Pick(key) if *key == (None, 3))),
            "{:?}",
            events.borrow()
        );
        rail::clear_slot_controls();
    }

    /// His picture 17: the tile whose card is open said `Click again to close` in a tooltip, and a tooltip is drawn inside the window it
    /// hangs from, which is the pill's own, 68 points wide: the words were cut at its edge. The card has its own close and says `esc close`,
    /// so the tile has no tooltip at all (what a tile is, is told by the bubble, which is a window of its own).
    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_open_tile_has_no_tooltip(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt as _;
        let _turn = one_at_a_time();
        rail::clear_slot_controls();
        let agents = vec![agent(1, Look::Working), agent(2, Look::Idle)];
        let state = cx.new(|_| RailState {
            theme: Theme::new(crate::theme::Appearance::Dark),
            mono: "Menlo".into(),
            agents: agents.clone(),
            card: Some(plain_card(agents[0].clone())),
            side: Side::Right,
            tucked: false,
            peek: None,
        });
        let handle = cx.update(|cx| {
            gpui_kit::init(cx);
            let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|cx| Pill::new(state.clone(), cx)))
                .expect("a window");
            handle
        });
        let seen = cx
            .update_window(handle, |_, window, cx| {
                let (w, h) = rail::rail_size(2);
                window.resize(gpui_kit::size(px(w as f32), px(h as f32)));
                window.bounds_changed(cx);
                crate::probe::forget_named("rail-");
                window.render_frame(cx);
                drawn(window, cx, &["rail-slot-1", "rail-slot-2"])
            })
            .unwrap();
        let tile = seen.of("rail-slot-1");
        // The pointer rests on the open tile as a hand rests, for longer than any tooltip waits.
        crate::probe::forget_named("tooltip");
        cx.update_window(handle, |_, window, cx| move_to(window, cx, (tile[0] + tile[2] / 2.0, tile[1] + tile[3] / 2.0))).unwrap();
        let rest = Duration::from_millis(1500);
        cx.executor().advance_clock(rest);
        crate::widgets::advance_clock(rest);
        cx.run_until_parked();
        let said = cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                window.render_frame(cx);
                crate::probe::all()
            })
            .unwrap();
        let tooltips: Vec<&str> = said.lines().filter(|line| line.starts_with("tooltip")).collect();
        assert!(tooltips.is_empty(), "the open tile says nothing in a tooltip: {tooltips:?}");
        rail::clear_slot_controls();
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_bubble_draws_its_lines_in_the_window_that_was_counted_for_them(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt as _;
        let _turn = one_at_a_time();
        let line = |words: &str, tone| rail::TipLine { words: words.to_string(), tone };
        let four = rail::Tip {
            chip: None,
            key: (None, 1),
            lines: vec![
                line("Fix the build", rail::TipTone::Plain),
                line("api", rail::TipTone::Quiet),
                line("Working 2m", rail::TipTone::State(Look::Working)),
                line("5 h limit 39%", rail::TipTone::Limit(rail::Level::Ok)),
            ],
        };
        let three = rail::Tip { key: (None, 2), lines: four.lines[..3].to_vec(), chip: None };
        let state = cx.new(|_| RailState {
            theme: Theme::new(crate::theme::Appearance::Dark),
            mono: "Menlo".into(),
            agents: Vec::new(),
            card: None,
            side: Side::Right,
            tucked: false,
            peek: None,
        });
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| {
                cx.new(|_| TipView::new(state.clone(), four.clone()))
            })
            .expect("a window")
        });
        let (w, h) = rail::tip_size(&four.lines);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(w as f32), px(h as f32)));
            window.bounds_changed(cx);
            crate::probe::forget_named("rail-");
            window.render_frame(cx);
            let seen = drawn(window, cx, &["rail-tip", "rail-tip-4"]);
            // The glass is the window but for the margins of a panel.
            let glass = seen.of("rail-tip");
            assert!(is(glass[0], PAD) && is(glass[1], PAD), "{glass:?}");
            assert!(is(glass[2], w - 2.0 * PAD) && is(glass[3], h - 2.0 * PAD), "{glass:?} in {w} x {h}");
            // The lines are in it, one under the other, each as tall as it was counted: the first is the title.
            let lines: Vec<[f32; 4]> = (1..=4).map(|n| seen.of(&format!("rail-tip-{n}"))).collect();
            assert!(is(lines[0][1], PAD + rail::TIP_INSET_Y) && is(lines[0][3], rail::TIP_TITLE_LINE), "{:?}", lines[0]);
            for (at, one) in lines.iter().enumerate() {
                assert!(is(one[0], PAD + rail::TIP_INSET_X) && is(one[2], w - 2.0 * (PAD + rail::TIP_INSET_X)), "{at}: {one:?}");
                if at > 0 {
                    assert!(is(one[3], rail::TIP_LINE), "{at}: {one:?}");
                    assert!(is(one[1], f64::from(bottom(lines[at - 1]))), "{at}: {one:?} under {:?}", lines[at - 1]);
                }
            }
            assert!(is(bottom(lines[3]) + rail::TIP_INSET_Y as f32, f64::from(bottom(glass))), "{:?} in {glass:?}", lines[3]);
        })
        .unwrap();
        // The pointer goes on to another tile: the bubble stays and says that tile's lines, which are fewer.
        view.update(cx, |view, cx| view.say(three.clone(), cx));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let seen = drawn(window, cx, &["rail-tip-3"]);
            assert!(seen.has("rail-tip-3") && !seen.has("rail-tip-4"), "{:?}", seen.0.keys().collect::<Vec<_>>());
            // None of these has the dot of a state before its first line, so none is drawn.
            assert!(!seen.has("rail-tip-dot"), "{:?}", seen.0.keys().collect::<Vec<_>>());
        })
        .unwrap();
        // build161 item 4: the sentence at the head of a tile that has a state is led by the dot of that state, 7 points, in the middle of the line's height.
        let asking = rail::Tip {
            key: (None, 3),
            lines: vec![line("Codex needs you", rail::TipTone::State(Look::Waiting)), line("api", rail::TipTone::Quiet)],
            chip: None,
        };
        view.update(cx, |view, cx| view.say(asking, cx));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let seen = drawn(window, cx, &["rail-tip-dot"]);
            let (dot, first) = (seen.of("rail-tip-dot"), seen.of("rail-tip-1"));
            assert!(is(dot[2], rail::TIP_DOT) && is(dot[3], rail::TIP_DOT), "{dot:?}");
            assert!(is(dot[0], f64::from(first[0])), "the dot begins the line: {dot:?} in {first:?}");
            assert!(is(dot[1] + dot[3] / 2.0, f64::from(first[1] + first[3] / 2.0)), "and is level with its middle: {dot:?} in {first:?}");
        })
        .unwrap();
        crate::probe::forget_named("rail-");
    }

    #[test]
    fn the_bubble_stands_beside_its_circle_on_the_inner_side_a_gap_from_the_pill() {
        let agents: Vec<Agent> = (1..=4).map(|pane| agent(pane, Look::Working)).collect();
        let line = |words: &str| rail::TipLine { words: words.to_string(), tone: rail::TipTone::Plain };
        let size = rail::tip_size(&[line("Fix the build"), line("api"), line("Working 2m")]);
        for side in [Side::Left, Side::Right] {
            let (pill, _) = looks(screen(), side, rail::MIDDLE, &agents, None, false);
            for slot in 0..4 {
                let look = tip_look(screen(), side, rail::MIDDLE, &agents, slot, size);
                let (frame, glass) = (look.frame, look.shapes[0]);
                assert_eq!((frame.w, frame.h), size, "{side:?} {slot}");
                // Level with its tile, as the card of that tile would be.
                assert!((frame.y + frame.h / 2.0 - rail::dot_level(pill.frame, slot)).abs() < 0.01, "{side:?} {slot}");
                // On the side that faces the screen, a gap from the capsule.
                match side {
                    Side::Left => assert_eq!(frame.x + glass.x, pill.frame.x + pill.frame.w - PAD + rail::APART, "{slot}"),
                    Side::Right => assert_eq!(frame.x + glass.x + glass.w, pill.frame.x + PAD - rail::APART, "{slot}"),
                }
                // The glass is the window but for the margins, and as round as a control.
                assert_eq!((glass.x, glass.y), (PAD, PAD));
                assert_eq!((glass.w, glass.h), (size.0 - 2.0 * PAD, size.1 - 2.0 * PAD));
                assert_eq!(glass.radius, f64::from(Form::Control.corner().points()));
                // The window, margins and all, covers no tile of the pill: a click on a tile is the pill's, bubble or none.
                for other in 0..4 {
                    // Mended to the NEW fact (build275): the column stands against the edge with the window's margin on its inner side only, so its middle is no longer the window's.
                    let column_middle = match side {
                        Side::Left => pill.frame.x + PILL_WIDTH / 2.0,
                        Side::Right => pill.frame.x + pill.frame.w - PILL_WIDTH / 2.0,
                    };
                    let (mid, level) = (column_middle, rail::dot_level(pill.frame, other));
                    let covers = frame.x < mid + rail::DOT / 2.0
                        && frame.x + frame.w > mid - rail::DOT / 2.0
                        && frame.y < level + rail::DOT / 2.0
                        && frame.y + frame.h > level - rail::DOT / 2.0;
                    assert!(!covers, "{side:?} {slot}: the bubble's window covers tile {other}");
                }
            }
        }
    }

    #[test]
    fn the_bubble_of_a_circle_at_the_end_of_the_screen_is_kept_inside_it() {
        let agents: Vec<Agent> = (1..=4).map(|pane| agent(pane, Look::Working)).collect();
        let size = (200.0, 90.0);
        // The rail pushed to the top and to the bottom of the edge: the tiles are by the ends of the screen, and the bubble
        // is kept from going out of it.
        for at in [0.0, 1.0] {
            for slot in 0..4 {
                let frame = tip_look(screen(), Side::Right, at, &agents, slot, size).frame;
                assert!(frame.y >= screen().y + rail::EDGE - PAD - 0.5, "{at} {slot}: {frame:?}");
                assert!(frame.y + frame.h <= screen().y + screen().h - rail::EDGE + PAD + 0.5, "{at} {slot}: {frame:?}");
            }
        }
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn only_cards_with_a_reply_field_focus_it_and_tool_buttons_do_not(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::InputEvent as _;
        use gpui_kit::test::TestWindowExt as _;
        let _turn = one_at_a_time();
        rail::clear_slot_controls();
        let live = plain_card(Agent { message: Some("Working".into()), ..agent(1, Look::Working) });
        let outside = plain_card(Agent {
            outside: Some(rail::Outside { host: "iTerm".into(), cwd: None, resume: None, quiet_secs: None }),
            ..agent(2, Look::Done)
        });
        let gone = plain_card(Agent {
            how: None,
            gone: Some(rail::Gone { last_seen_secs: Some(60), agents: 1, waiting: 0, why: Some("Connection refused".into()), stuck: false }),
            ..agent(3, Look::Error)
        });
        let held = Card {
            pending: Some(rail::Pending {
                key: (None, 1),
                title: "Claude Code".into(),
                label: "Yes".into(),
                hold: 2.0,
                serial: 1,
                stage: rail::Stage::Held,
                option: 0,
            }),
            ..live.clone()
        };
        assert!(card_can_reply(&live));
        assert!(!card_can_reply(&outside));
        assert!(!card_can_reply(&gone));
        assert!(!card_can_reply(&held));

        let state = cx.new(|_| RailState {
            theme: Theme::new(crate::theme::Appearance::Dark),
            mono: "Menlo".into(),
            agents: vec![live.agent.clone(), outside.agent.clone()],
            card: Some(live.clone()),
            side: Side::Right,
            tucked: false,
            peek: None,
        });
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| CardView::new(state.clone(), window, cx))
            })
            .expect("a window")
        });
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&live) as f32)));
            window.bounds_changed(cx);
            crate::probe::forget_named("rail-");
            window.render_frame(cx);
            // Clicking `rail-stop` must not put the keyboard into the reply field.
            let stop = crate::probe::centre("rail-stop").expect("rail-stop drawn");
            let position = gpui_kit::point(px(stop.0), px(stop.1));
            window.dispatch_event(
                gpui_kit::MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers: Default::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                gpui_kit::MouseUpEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers: Default::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
            assert!(!view.read(cx).typing(window, cx), "clicking Stop must not focus the reply field");
            // Focusing the reply field on a live card and then switching to an outside card returns focus to the card.
            view.update(cx, |this, cx| this.take_keyboard(true, window, cx));
            assert!(view.read(cx).typing(window, cx));
        })
        .unwrap();
        state.update(cx, |state, cx| {
            state.card = Some(outside.clone());
            cx.notify();
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(!view.read(cx).typing(window, cx), "switching to an outside card releases the reply field focus");
            assert!(crate::probe::centre("rail-stop").is_none(), "stale rail-stop probe cleared on outside card");
            assert!(crate::probe::centre("rail-reply").is_none(), "stale rail-reply probe cleared on outside card");
            assert!(crate::probe::centre("rail-forget").is_some(), "rail-forget drawn on outside card");
        })
        .unwrap();
        rail::clear_slot_controls();
    }

    /// A click, as the pointer makes it, on the middle of what was drawn under `name`: it comes there first and a frame is drawn
    /// for it, so that what shows only while the head is pointed at is there to be pressed.
    #[cfg(feature = "offscreen")]
    fn click(window: &mut Window, cx: &mut App, name: &str) {
        use gpui_kit::InputEvent as _;
        use gpui_kit::test::TestWindowExt as _;
        let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} was not drawn"));
        let position = gpui_kit::point(px(x), px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: Default::default() }),
            cx,
        );
        window.render_frame(cx);
        window.dispatch_event(
            gpui_kit::MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            gpui_kit::MouseUpEvent { button: MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }
                .to_platform_input(),
            cx,
        );
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_head_of_a_card_has_the_toggle_of_the_order_of_the_rail_and_a_click_goes_to_the_other_order(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt as _;
        let _turn = one_at_a_time();
        rail::clear_slot_controls();
        let (working, asking) = (agent(1, Look::Working), agent(2, Look::Waiting));
        let card = plain_card(working.clone());
        let state = cx.new(|_| RailState {
            theme: Theme::new(crate::theme::Appearance::Dark),
            mono: "Menlo".into(),
            agents: vec![working.clone(), asking.clone()],
            card: Some(card.clone()),
            side: Side::Right,
            tucked: false,
            peek: None,
        });
        let events: Rc<RefCell<Vec<RailEvent>>> = Rc::new(RefCell::new(Vec::new()));
        let handle = cx.update(|cx| {
            gpui_kit::init(cx);
            let events = events.clone();
            cx.subscribe(&state, move |_, event: &RailEvent, _| events.borrow_mut().push(event.clone())).detach();
            let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| CardView::new(state.clone(), window, cx))
            })
            .expect("a window");
            handle
        });
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
            window.bounds_changed(cx);
            crate::probe::forget_named("rail-");
            window.render_frame(cx);
            let seen = drawn(window, cx, &["rail-card-title", "rail-sort-mode", "rail-card-pin"]);
            // It stands in the head before the pin, over the end of the name (the tools lie over it and take no room from it).
            let (title, sort, pin) = (seen.of("rail-card-title"), seen.of("rail-sort-mode"), seen.of("rail-card-pin"));
            assert!(sort[0] > title[0] && right(sort) <= pin[0] + 1.0 && right(title) > sort[0], "{title:?} {sort:?} {pin:?}");
            assert!(is(sort[3], 24.0), "{sort:?}");
            assert_eq!(rail::sort_mode(), rail::SortMode::Priority);
            // One click: the order of the panes.
            click(window, cx, "rail-sort-mode");
        })
        .unwrap();
        assert_eq!(rail::sort_mode(), rail::SortMode::Order);
        // The shell is asked to put the rail in order again, which is what builds the list from the window.
        assert!(events.borrow().iter().any(|event| matches!(event, RailEvent::Step(0))), "{:?}", events.borrow());
        let order = |cx: &mut gpui_kit::TestAppContext| -> Vec<u32> {
            state.read_with(cx, |state, _| state.agents.iter().map(|agent| agent.key.1).collect())
        };
        assert_eq!(order(cx), [1, 2], "the one that asks does not go first by order");

        // Another: what needs the user comes first again.
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            click(window, cx, "rail-sort-mode");
        })
        .unwrap();
        assert_eq!(rail::sort_mode(), rail::SortMode::Priority);
        assert_eq!(order(cx), [2, 1], "the one that asks goes first by priority");
        rail::clear_slot_controls();
    }

    /// Four panes on the rail, of which two (2 and 3) were begun by the first, arranged and noted as the window does it.
    #[cfg(feature = "offscreen")]
    fn a_family() -> Vec<Agent> {
        let mut agents = vec![agent(1, Look::Working), agent(2, Look::Idle), agent(3, Look::Waiting), agent(4, Look::Idle)];
        rail::set_parent(&(None, 2), Some((None, 1)));
        rail::set_parent(&(None, 3), Some((None, 1)));
        rail::arrange(&mut agents);
        rail::set_family(&agents);
        agents
    }

    #[test]
    fn the_pill_is_as_tall_as_it_has_slots_and_a_card_that_stands_under_another_opens_by_that_slot() {
        rail::clear_slot_controls();
        let mut agents = vec![agent(1, Look::Working), agent(2, Look::Idle), agent(3, Look::Waiting), agent(4, Look::Idle)];
        let flat = looks(screen(), Side::Right, rail::MIDDLE, &agents, None, false).0;
        rail::set_parent(&(None, 2), Some((None, 1)));
        rail::set_parent(&(None, 3), Some((None, 1)));
        rail::arrange(&mut agents);
        // The family asks (3 does), so it is first: its head, then the two under it, then the one on its own.
        assert_eq!(agents.iter().map(|agent| agent.key.1).collect::<Vec<_>>(), [1, 3, 2, 4]);
        let nested = looks(screen(), Side::Right, rail::MIDDLE, &agents, None, false).0;
        let heads = rail::heads(&agents);
        assert_eq!(heads.len(), 2);
        // Two slots, and not four: the pill is as tall as it is for two agents, and the column of its plate with it.
        assert_eq!(nested.frame, looks(screen(), Side::Right, rail::MIDDLE, &heads, None, false).0.frame);
        assert!(nested.frame.h < flat.frame.h, "{nested:?} against {flat:?}");
        // Mended to the NEW fact (build275): the plate has no glass shape; its column is what is as tall as the pill (the glass shape was).
        assert!(nested.shapes.is_empty());
        let column = plate_look(&nested, None, Side::Right, false, None).parts.expect("the plate says where its column is").column;
        assert_eq!(column.h, rail::pill_height(2));
        // The card of a pane under another opens level with the tile of the one above, where the card of that one does
        // (the cards are as tall as each other here, and the one of the pane on its own is by the second slot).
        let card_at = |pane: u32| {
            let card = Card { agent: agents.iter().find(|agent| agent.key.1 == pane).unwrap().clone(), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Default::default() };
            looks(screen(), Side::Right, rail::MIDDLE, &agents, Some(&card), false).1.expect("a card").frame
        };
        let (head, kid, alone) = (card_at(1), card_at(3), card_at(4));
        assert_eq!(head, kid, "the card of a pane under another is by the slot of the one above");
        assert_ne!(alone.y, head.y, "the pane on its own has the second slot: {alone:?} against {head:?}");
        rail::clear_slot_controls();
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn a_pane_that_another_began_has_no_dot_on_its_parents_tile_and_a_line_in_its_card(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt as _;
        let _turn = one_at_a_time();
        rail::clear_slot_controls();
        let agents = a_family();
        let heads = rail::heads(&agents);
        let state = cx.new(|_| RailState {
            theme: Theme::new(crate::theme::Appearance::Dark),
            mono: "Menlo".into(),
            agents: agents.clone(),
            card: None,
            side: Side::Right,
            tucked: false,
            peek: None,
        });
        let events: Rc<RefCell<Vec<RailEvent>>> = Rc::new(RefCell::new(Vec::new()));
        let (pill_handle, card_handle) = cx.update(|cx| {
            gpui_kit::init(cx);
            let events = events.clone();
            cx.subscribe(&state, move |_, event: &RailEvent, _| events.borrow_mut().push(event.clone())).detach();
            let (pill, _) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| {
                cx.new(|cx| Pill::new(state.clone(), cx))
            })
            .expect("a window");
            let (card, _) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| CardView::new(state.clone(), window, cx))
            })
            .expect("a window");
            (pill, card)
        });

        // The pill: a tile for each of the two heads and NO dot on the first for the two panes under it (MENDED to the new fact, his A991g: the tile has the one
        // dot of its own state; the small dots that lay along its rim, `rail-slot-0-dot-N`, said the panes again, and the card says them in its one row).
        cx.update_window(pill_handle, |_, window, cx| {
            let (w, h) = rail::rail_size(heads.len());
            window.resize(gpui_kit::size(px(w as f32), px(h as f32)));
            window.bounds_changed(cx);
            crate::probe::forget_named("rail-");
            window.render_frame(cx);
            let seen = drawn(window, cx, &["rail-slot-1", "rail-slot-2"]);
            assert!(!seen.has("rail-slot-3"), "a pane that another began has no tile: {:?}", seen.0.keys().collect::<Vec<_>>());
            let (first, second) = (seen.of("rail-slot-1"), seen.of("rail-slot-2"));
            assert!(is(second[1] - first[1], DOT + rail::DOT_GAP), "{first:?} {second:?}");
            let dots: Vec<&String> = seen.0.keys().filter(|name| name.contains("-dot-")).collect();
            assert!(dots.is_empty(), "no small dot lies on a tile for the panes under it: {dots:?}");
        })
        .unwrap();

        // The card of the head: one line for the panes under it, folded.
        let head = plain_card(agents[0].clone());
        assert_eq!(agents[0].key.1, 1);
        state.update(cx, |state, cx| {
            state.card = Some(head.clone());
            cx.notify();
        });
        let draw_card = |cx: &mut gpui_kit::TestAppContext| {
            let card = head.clone();
            cx.update_window(card_handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
                window.bounds_changed(cx);
                crate::probe::forget_named("rail-");
                window.render_frame(cx);
                let seen = drawn(window, cx, &["rail-card-body", "rail-kids-toggle"]);
                let blocks = rail::blocks_of(&card, rail::limits_told(&card.agent));
                assert_eq!(blocks, [rail::Block::Kids]);
                // What was counted is what was drawn: the body is as tall as the block says.
                let counted = rail::body_height(&blocks, &card);
                assert!(is(seen.of("rail-card-body")[3], counted), "{:?} for {counted}", seen.of("rail-card-body"));
                seen
            })
            .unwrap()
        };
        let seen = draw_card(cx);
        assert!(!seen.has("rail-kid-1"), "folded, there is the line and no list");
        // MENDED to the new fact: the line is as tall as the other rows that open something (`rail::ACTIVITY`), and the panes under it are `KID_ROW` each.
        assert!(is(seen.of("rail-kids-toggle")[3], rail::ACTIVITY), "{:?}", seen.of("rail-kids-toggle"));

        // A click on the line opens the list: the shell is asked to put the windows in order again (the card is taller).
        events.borrow_mut().clear();
        cx.update_window(card_handle, |_, window, cx| click(window, cx, "rail-kids-toggle")).unwrap();
        assert!(rail::is_expanded(&(None, 1)));
        assert!(events.borrow().iter().any(|event| matches!(event, RailEvent::Step(0))), "{:?}", events.borrow());
        let seen = draw_card(cx);
        assert!(seen.has("rail-kid-1") && seen.has("rail-kid-2") && !seen.has("rail-kid-3"), "{:?}", seen.0.keys().collect::<Vec<_>>());
        // The list hangs from the line: its rows are indented under it, and each is a row of the one height.
        let (line, first, second) = (seen.of("rail-kids-toggle"), seen.of("rail-kid-1"), seen.of("rail-kid-2"));
        assert!(is(first[3], rail::KID_ROW) && is(second[1] - first[1], rail::KID_ROW), "{first:?} {second:?}");
        assert!(is(first[1] - line[1], rail::ACTIVITY), "{line:?} {first:?}");

        // A click on a row opens the card of that pane: the one that asks is the first.
        events.borrow_mut().clear();
        cx.update_window(card_handle, |_, window, cx| click(window, cx, "rail-kid-1")).unwrap();
        assert!(events.borrow().iter().any(|event| matches!(event, RailEvent::Pick(key) if *key == (None, 3))), "{:?}", events.borrow());

        // And one on the line again folds it.
        cx.update_window(card_handle, |_, window, cx| click(window, cx, "rail-kids-toggle")).unwrap();
        assert!(!rail::is_expanded(&(None, 1)));
        rail::clear_slot_controls();
    }

    #[test]
    fn outside_press_closes_card_unless_on_pill_or_card_or_typing_or_held_or_began_inside() {
        let agents = [agent(1, Look::Working), agent(2, Look::Waiting)];
        let asked = Card { agent: agents[0].clone(), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Default::default() };
        let (pill, card) = looks(screen(), Side::Right, rail::MIDDLE, &agents, Some(&asked), false);
        let pill = pill.frame;
        let card = card.expect("card look").frame;

        let outside = (200.0, 450.0);
        let on_card = (card.x + card.w / 2.0, card.y + card.h / 2.0);
        let on_pill = (pill.x + pill.w / 2.0, pill.y + pill.h / 2.0);
        let on_pill_gap = (pill.x + pill.w / 2.0, pill.y + PAD + PILL_PAD + DOT + 2.0);

        assert!(should_close_card_on_press(outside, pill, card, false, false), "press outside both panels closes the card");
        assert!(!should_close_card_on_press(on_card, pill, card, false, false), "press on the card does not close it");
        assert!(!should_close_card_on_press(on_pill, pill, card, false, false), "press on a pill tile does not close it");
        assert!(!should_close_card_on_press(on_pill_gap, pill, card, false, false), "press on the pill gap does not close it");
        assert!(!should_close_card_on_press(outside, pill, card, true, false), "press outside while a reply is typed or an answer is held does not close it");
        assert!(!should_close_card_on_press(outside, pill, card, false, true), "a drag that began inside and moved outside does not close it");
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn escape_on_pill_or_card_closes_card_or_undoes_pending(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt as _;
        let _turn = one_at_a_time();
        rail::clear_slot_controls();
        let first = agent(1, Look::Working);
        let card = plain_card(first.clone());
        let state = cx.new(|_| RailState {
            theme: Theme::new(crate::theme::Appearance::Dark),
            mono: "Menlo".into(),
            agents: vec![first.clone()],
            card: Some(card.clone()),
            side: Side::Right,
            tucked: false,
            peek: None,
        });
        let events: Rc<RefCell<Vec<RailEvent>>> = Rc::new(RefCell::new(Vec::new()));
        let (pill_handle, card_handle) = cx.update(|cx| {
            gpui_kit::init(cx);
            let events = events.clone();
            cx.subscribe(&state, move |_, event: &RailEvent, _| events.borrow_mut().push(event.clone())).detach();
            let (pill, _) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| {
                cx.new(|cx| Pill::new(state.clone(), cx))
            })
            .expect("pill window");
            let (card, _) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| CardView::new(state.clone(), window, cx))
            })
            .expect("card window");
            (pill, card)
        });

        let press_esc = |handle: AnyWindowHandle, cx: &mut gpui_kit::TestAppContext| {
            cx.update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                window.dispatch_event(
                    gpui_kit::PlatformInput::KeyDown(KeyDownEvent {
                        keystroke: gpui_kit::Keystroke::parse("escape").unwrap(),
                        is_held: false,
                        prefer_character_input: false,
                    }),
                    cx,
                );
            })
            .unwrap();
        };

        press_esc(pill_handle, cx);
        assert_eq!(events.borrow().as_slice(), &[RailEvent::Close], "Esc on the pill closes the open card");

        events.borrow_mut().clear();
        press_esc(card_handle, cx);
        assert_eq!(events.borrow().as_slice(), &[RailEvent::Close], "Esc on the card closes the open card");

        state.update(cx, |state, cx| {
            state.card.as_mut().unwrap().pending = Some(rail::Pending {
                key: (None, 1),
                title: "Claude Code".into(),
                label: "Yes".into(),
                hold: 2.0,
                serial: 1,
                stage: rail::Stage::Held,
                option: 0,
            });
            cx.notify();
        });
        events.borrow_mut().clear();
        press_esc(pill_handle, cx);
        assert_eq!(events.borrow().as_slice(), &[RailEvent::Undo], "Esc on the pill undoes a held answer");

        // Clicking `rail-dismiss` on the card header emits `RailEvent::Dismiss`.
        events.borrow_mut().clear();
        cx.update_window(card_handle, |_, window, cx| {
            crate::probe::forget_named("rail-");
            window.render_frame(cx);
            click(window, cx, "rail-dismiss");
        })
        .unwrap();
        assert_eq!(events.borrow().as_slice(), &[RailEvent::Dismiss], "clicking rail-dismiss puts the rail away");

        // With no card open, Esc on the pill puts the rail away (`RailEvent::Dismiss`).
        state.update(cx, |state, cx| {
            state.card = None;
            cx.notify();
        });
        events.borrow_mut().clear();
        press_esc(pill_handle, cx);
        assert_eq!(events.borrow().as_slice(), &[RailEvent::Dismiss], "Esc on the pill with no card open puts the rail away");

        // `Host::dismiss` clears `forced` and `hovered` and holds the dismissal until a new urgent agent arrives.
        cx.update(|cx| {
            let mut host = Host::new(Theme::new(crate::theme::Appearance::Dark), "Menlo".into(), Show::Always, Side::Right, true, cx);
            host.force(true);
            host.set_hovered(true);
            let one_urgent = vec![agent(1, Look::Error)];
            host.dismiss(Tally::of(&one_urgent).urgent());
            assert!(!host.forced() && !host.hovered());
            assert!(!host.wanted(&one_urgent, false), "dismissed rail stays away with the same urgent count");
            let two_urgent = vec![agent(1, Look::Error), agent(2, Look::Waiting)];
            assert!(host.wanted(&two_urgent, false), "a new urgent agent breaks the dismissal");
        });
        rail::clear_slot_controls();
    }

    /// Work is told by motion, not by the accent: in every scheme the colour of Working is not the accent, is not the faint dot of an idle
    /// agent (the ring that turns and the dot that stands still are both told from it), and is not the colour of waiting, done or failed.
    #[test]
    fn work_is_told_apart_from_idle_in_every_scheme_and_is_not_the_accent() {
        use crate::theme::{contrast, over, to_hsla};
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let name = scheme.name;
            let (working, idle) = (tone(Look::Working, &theme), tone(Look::Idle, &theme));
            assert_ne!(working, idle, "{name}: Working is told from Idle");
            assert_ne!(working, theme.accent, "{name}: work is not the accent");
            for other in [Look::Waiting, Look::Done, Look::Error] {
                assert_ne!(working, tone(other, &theme), "{name}: Working is told from {other:?}");
            }
            // With motion (the quiet words) and without it (the text's own colour) the mark reads against what the faint dot reads on.
            let ground = to_hsla(theme.term.bg);
            for (what, colour) in [("the ring that turns", theme.text_dim), ("the dot that stands still", theme.text)] {
                assert_ne!(colour, theme.text_faint, "{name}: {what} is not the idle dot");
                assert!(
                    contrast(over(colour, ground), ground) > contrast(over(theme.text_faint, ground), ground),
                    "{name}: {what} reads more than the faint dot of an idle agent"
                );
            }
        }
    }
}
