//! The Timeline, the fourth way the overview tells the tabs: a card with a lane for each agent and, along the last half hour or so, a pill
//! for each run it made. What each lane holds and where each pill lies is `crate::timeline`'s (pure, and tested without a window); this
//! file makes the seats of it from the agents and the managers' feeds, and draws what it says.
//!
//! Nothing here moves: a run that is going on is a grey pill with a dot that stands still and a thin edge at "now", and the only clock is
//! the overview's own repaint every half second, which moves the pills a little to the left. What was never kept is not drawn (the
//! window shows what it remembers), and a pill that asks has the inline "Answer" button (with the lane's "Needs you" chip and the
//! header's count), which goes to the pane's question and never answers it.

use super::*;
use crate::activity::Verb;
use crate::design::{self, Tone};
use crate::family;
use crate::scale::lens;
use crate::timeline::{self as data, Lane, Pill, Placed, Run, Seat, Timeline};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

/// What the head of the card says of how many need the person (the bar's number), and how far a lane's second line may run on past its
/// column over the lane's own empty track: each is a small piece of the card with its own tests.
#[path = "timeline_head.rs"]
mod head;
#[path = "timeline_spill.rs"]
mod spill;
use head::Head;

// ---- the sizes ----------------------------------------------------------------------------------------------------------

/// How many seconds the drawn clock steps by when motion is off (15 s = 4.5 pt at 18 pt a minute).
const STILL_STEP_SECS: u64 = 15;

/// The card is let be this wide at the most, and is centred; under `WIDE_FROM` the label of a lane is its tile alone.
const CARD_MOST: f32 = 960.0;
const CARD_LEAST: f32 = 240.0;
const WIDE_FROM: f32 = 640.0;
/// The label column of a lane where there is room for words: what the widest line that a lane says in it needs, measured in the window's
/// face at 100 per cent. After the chip "Needs you" (its word is 55.6 points, with 5 at each side and the gap behind it, 69.6) comes the
/// longest name of an agent, "Cursor Agent" (71.9 at 11.5 points), and with the tile, the gap that follows it and the point that the layout
/// is let be out by (`LABEL_EDGE`) that is 174.5, so 176. The data's `LABEL_PT` is 128, which has no room for "Reviewer" and the chip in
/// one line, and the 160 that came after it still cut "Cursor Agent" to "Cursor A...". A line that is longer than this (a task, a folder)
/// is cut at a whole word and holds all of itself in the lane's tooltip (`fit::tail`).
const LABEL_W: f32 = 176.0;
/// The line over the card's lanes, the line of the minutes, a lane, a pill in it, and the tile of the agent in the lane.
const CARD_HEAD: f32 = 48.0;
const AXIS_H: f32 = 26.0;
const LANE_H: f32 = 48.0;
const PILL_H: f32 = 28.0;
const TILE: f32 = 24.0;
/// The room at the left of the card and between its label column and its track (together with the room at the right, 32, they are
/// `TRACK_GUTTER_PT` of the data).
const PAD: f32 = design::MD;
const GAP: f32 = design::MD;
/// The least a track is let be, whatever the window.
const MIN_TRACK: f32 = 90.0;
/// How wide the edge at "now" of a run that is going on is, and how far it stands in from the pill's top and bottom.
const EDGE_W: f32 = 2.2;
const EDGE_IN: f32 = 3.0;
/// The least width of a veil that says why it is there (under it a veil is a shade, with no room for a word of it), the room that it lets go
/// of the track over at its right edge, and the room round its words, which are set on as many lines as there are words to a line.
const VEIL_WORDS_FROM: f32 = 72.0;
const VEIL_SOFT: f32 = 16.0;
const VEIL_PAD: f32 = 6.0;
/// How far an open left edge of a run (its start is not known) fades out, at the most (a pill that is narrower has a fade of two fifths of
/// itself, or it would be all fade), and the dashes of a hand-off: a point thick, as long as the gap.
const OPEN_FADE: f32 = 24.0;
const DASH: f32 = 3.0;
/// What a pill shows: the room at each end, between its parts, a glyph, and how much a word needs to be drawn at all.
const PILL_PAD: f32 = 8.0;
const PILL_GAP: f32 = 6.0;
const GLYPH: f32 = crate::controls::ICON_SMALL;
const DOT: f32 = 7.0;
const TEXT_ROOM: f32 = 14.0;
/// The inline "Answer" button on a pill that asks, and the least width a live asking pill is drawn at so the button fits.
const ANSWER_H: f32 = 20.0;
const ANSWER_W: f32 = 54.0;
const ASK_PILL_MIN: f32 = 88.0;
/// How high the two chips that are buttons are drawn: the one over the lanes (`timeline-needs`, 12 pt words) and the one of a lane that asks
/// (`timeline-needs-N`, 11 pt). Fixed, as they were by their words (23 and 20 points), so that the box that they are found in
/// (`found_in_a_box`) can take back exactly what it adds.
const NEEDS_H: f32 = 23.0;
const LANE_CHIP_H: f32 = 20.0;
/// The room inside a lane's chip at each side of its word, and what a line of the label keeps back from the end of its column when it is
/// worked out whether the line fits (`fit`): a point, since a layout rounds a box to a half and the sum must not be the one that is wrong
/// by it.
const CHIP_PAD: f32 = 5.0;
const LABEL_EDGE: f32 = 1.0;
const INERT_OPACITY: f32 = 0.55;
const NOT_IN_PANE_TIP: &str = "not in a pane any more";

/// The box that the pointer finds a button of the Timeline in when it is drawn `drawn_h` points high, less than `HIT` (a chip is as wide
/// as its words, which is why `controls::hit_box`, for a control of a fixed width, is not used): `HIT` high, round the drawn control and
/// centred on it, with the margins that take the extra points back, so that nothing beside it moves. The handlers and the tooltip go on
/// the box and the fill and its hover on the drawn control, by the box's group.
fn found_in_a_box(id: impl Into<ElementId>, drawn_h: f32) -> Stateful<Div> {
    let down = (crate::controls::HIT - drawn_h).max(0.0);
    div().id(id).flex_none().h(px(drawn_h + down)).my(px(-down / 2.0)).flex().items_center()
}

// ---- what the Timeline keeps of its last frame -------------------------------------------------------------------------

/// What was drawn of one pill: the pane that it goes to (none where that pane is not in this window), where its middle lay along the
/// track, and whether the pill is a live asking pill.
type Drawn = (Option<PaneId>, f32, bool);

/// What the label of a lane said in the last frame, for `describe` and for a test: its name and its second line as they were set (none where
/// the label is the tile alone), and the tooltip that holds all of them (a title and a line) when either was cut at its tail.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Said {
    pub(super) name: Option<String>,
    pub(super) line: Option<String>,
    pub(super) tip: Option<(String, String)>,
}

/// What `State` remembers about a lane's latest pill so a state turn blends from its previous state.
struct TurnSlot {
    key: data::Key,
    current: Pill,
    from: Pill,
    at: Instant,
}

/// What `State` remembers about a lane's chip ("Needs you" / "Idle") so it fades in and out.
struct ChipSlot {
    key: data::Key,
    current: Option<Pill>,
    shown: Option<Pill>,
    going_out: bool,
    at: Instant,
}

/// What the Timeline remembers of its last frame.
#[derive(Default)]
pub(super) struct State {
    /// The lane and the pill the keys are on, none until an arrow has moved them.
    pub(super) at: Cell<Option<(usize, usize)>>,
    /// For each lane as it was drawn, the pane of each pill (none for a pane that is not in this window) and where its middle lay along the
    /// track: the arrows and Return go by this, and so does a script.
    drawn: RefCell<Vec<Vec<Drawn>>>,
    /// How many minutes the last frame's track held.
    window: Cell<u32>,
    /// For each lane (`key`), the last state of its latest pill and the `(from, at)` of any state turn on it.
    turns: RefCell<Vec<TurnSlot>>,
    /// For each lane (`key`), `(current_chip, shown_chip, going_out, changed_at)` for the lane chip ("Needs you" / "Idle").
    chips: RefCell<Vec<ChipSlot>>,
    /// For each lane (`key`), the arrival instant of each run on it (so a new pill and its link fade in together).
    arrivals: RefCell<Vec<(data::Key, Vec<Instant>)>>,
    /// For each lane as it was drawn, the `PaneId` its `Seat` came from (`None` when the agent is gone or outside Cursio).
    panes: RefCell<Vec<Option<PaneId>>>,
    /// For each lane as it was drawn, what its label said and what its tooltip holds.
    said: RefCell<Vec<Said>>,
}

impl State {
    /// Where the middle of each pill lay, lane by lane, as `step_timeline` wants it.
    pub(super) fn centres(&self) -> Vec<Vec<f32>> {
        self.drawn.borrow().iter().map(|lane| lane.iter().map(|&(_, centre, _)| centre).collect()).collect()
    }

    /// The pane of the pill at `at`, and whether that pill is asking: none when there is no such pill.
    fn pill_at(&self, (lane, pill): (usize, usize)) -> Option<(Option<PaneId>, bool)> {
        self.drawn.borrow().get(lane)?.get(pill).map(|&(pane, _, asks)| (pane, asks))
    }

    /// For each lane and run of `lanes` at `raw_now`, the `(from, since_at)` of its state turn.
    fn record_turns(&self, lanes: &[Lane], raw_now: Instant) -> Vec<Vec<(Pill, Instant)>> {
        let mut stored = self.turns.borrow_mut();
        let mut out = Vec::with_capacity(lanes.len());
        for lane in lanes {
            let mut lane_turns = Vec::with_capacity(lane.runs.len());
            for (run_idx, run) in lane.runs.iter().enumerate() {
                let is_last = run_idx + 1 == lane.runs.len();
                let since_default = run.state_since.unwrap_or(raw_now);
                let model_from = if run.state == Pill::Running
                    && ((!run.whole
                        && run_idx > 0
                        && lane.runs[run_idx - 1].state == Pill::Needs
                        && lane.runs[run_idx - 1].ended == run.began)
                        || run.state_since == Some(raw_now))
                {
                    Pill::Needs
                } else {
                    run.state
                };
                if !is_last {
                    lane_turns.push((model_from, since_default));
                    continue;
                }
                if let Some(entry) = stored.iter_mut().find(|slot| slot.key == lane.key) {
                    if entry.current != run.state {
                        let from = entry.current;
                        let span = turn_span(from, run.state);
                        let at = run
                            .state_since
                            .filter(|&sc| raw_now.saturating_duration_since(sc) < span)
                            .unwrap_or(raw_now);
                        *entry = TurnSlot { key: lane.key.clone(), current: run.state, from, at };
                    }
                    lane_turns.push((entry.from, entry.at));
                } else {
                    let span = turn_span(model_from, run.state);
                    let (from, at) = if model_from != run.state
                        && run.state_since.is_some_and(|sc| raw_now.saturating_duration_since(sc) < span)
                    {
                        (model_from, since_default)
                    } else {
                        (run.state, since_default)
                    };
                    stored.push(TurnSlot { key: lane.key.clone(), current: run.state, from, at });
                    lane_turns.push((from, at));
                }
            }
            out.push(lane_turns);
        }
        stored.retain(|slot| lanes.iter().any(|lane| lane.key == slot.key));
        out
    }

    /// For each lane of `lanes` at `raw_now`, the `(shown_state, going_out, since_at)` of its lane chip ("Needs you" / "Idle").
    fn record_chips(&self, lanes: &[Lane], raw_now: Instant) -> Vec<(Option<Pill>, bool, Instant)> {
        let mut stored = self.chips.borrow_mut();
        let settled = raw_now.checked_sub(widgets::Tempo::LEAVE.time).unwrap_or(raw_now);
        let mut out = Vec::with_capacity(lanes.len());
        for lane in lanes {
            let current = lane_chip(lane.state).map(|_| lane.state);
            if let Some(entry) = stored.iter_mut().find(|slot| slot.key == lane.key) {
                if entry.current != current {
                    match current {
                        Some(state) => {
                            *entry = ChipSlot { key: lane.key.clone(), current: Some(state), shown: Some(state), going_out: false, at: raw_now };
                        }
                        None => {
                            *entry = ChipSlot { key: lane.key.clone(), current: None, shown: entry.current, going_out: true, at: raw_now };
                        }
                    }
                }
                out.push((entry.shown, entry.going_out, entry.at));
            } else {
                stored.push(ChipSlot { key: lane.key.clone(), current, shown: current, going_out: false, at: settled });
                out.push((current, false, settled));
            }
        }
        stored.retain(|slot| lanes.iter().any(|lane| lane.key == slot.key));
        out
    }

    /// For each lane and run of `lanes` at `raw_now`, the arrival instant `since_at` of that pill (and of any link into it).
    fn record_arrivals(&self, lanes: &[Lane], turns: &[Vec<(Pill, Instant)>], raw_now: Instant) -> Vec<Vec<Instant>> {
        let mut stored = self.arrivals.borrow_mut();
        let first_frame = stored.is_empty();
        let settled = raw_now.checked_sub(widgets::Tempo::ARRIVE.time).unwrap_or(raw_now);
        let mut out = Vec::with_capacity(lanes.len());
        for (lane_idx, lane) in lanes.iter().enumerate() {
            if let Some(entry) = stored.iter_mut().find(|(key, _)| *key == lane.key) {
                let prev_len = entry.1.len();
                if lane.runs.len() < prev_len {
                    entry.1.truncate(lane.runs.len());
                } else if lane.runs.len() > prev_len {
                    for run_idx in prev_len..lane.runs.len() {
                        // A split from a state turn (`Needs -> Running`) blends its colour and does not fade in from zero.
                        let is_turn = turns
                            .get(lane_idx)
                            .and_then(|lt| lt.get(run_idx))
                            .is_some_and(|&(from, _)| from != lane.runs[run_idx].state);
                        entry.1.push(if is_turn { settled } else { raw_now });
                    }
                }
                out.push(entry.1.clone());
            } else {
                let at = if first_frame { settled } else { raw_now };
                let times = vec![at; lane.runs.len()];
                stored.push((lane.key.clone(), times.clone()));
                out.push(times);
            }
        }
        stored.retain(|(key, _)| lanes.iter().any(|lane| lane.key == *key));
        out
    }
}

/// What a frame tells each pill that it draws.
struct Frame {
    /// The moment the frame was made for: every length and every "ago" is taken from it, never from the clock again.
    now: Instant,
    /// The unrounded moment the frame was made at, for sub-second transitions.
    raw_now: Instant,
    /// Whether motion is wanted on this frame.
    moves: bool,
    /// The lanes are a picture's story and not the agents of the window.
    story: bool,
    /// The pill the keys are on.
    keyed: Option<(usize, usize)>,
    /// For each `(lane, run)`, the `(from, since_at)` of its state turn.
    turns: Vec<Vec<(Pill, Instant)>>,
    /// For each lane, `(shown_state, going_out, since_at)` of its lane chip.
    chips: Vec<(Option<Pill>, bool, Instant)>,
    /// For each `(lane, run)`, the arrival instant `since_at` of that pill and its link.
    arrivals: Vec<Vec<Instant>>,
}

impl Frame {
    /// Whether any pill state blend, lane chip fade, or new pill/link arrival is still in flight on this frame.
    fn moving(&self, lanes: &[Lane]) -> bool {
        if !self.moves {
            return false;
        }
        let turn_active = lanes.iter().enumerate().any(|(i, lane)| {
            lane.runs.iter().enumerate().any(|(j, run)| {
                self.turns
                    .get(i)
                    .and_then(|lt| lt.get(j))
                    .is_some_and(|&(from, at)| from != run.state && self.raw_now.saturating_duration_since(at) < turn_span(from, run.state))
            })
        });
        let chip_active = self.chips.iter().any(|&(shown, going_out, at)| {
            let span = if going_out { widgets::Dur::FAST } else { widgets::Tempo::LEAVE.time };
            shown.is_some() && self.raw_now.saturating_duration_since(at) < span
        });
        let arrival_active = self.arrivals.iter().any(|lane_arrivals| {
            lane_arrivals
                .iter()
                .any(|&at| self.raw_now.saturating_duration_since(at) < widgets::Tempo::ARRIVE.time)
        });
        turn_active || chip_active || arrival_active
    }
}

// ---- the plain functions ------------------------------------------------------------------------------------------------

/// The moment the Timeline draws for: `now` as it is when motion is wanted, and `now` stepped by `STILL_STEP_SECS` (15 s, or 4.5 pt at 18
/// pt a minute) when it is not, so the right edge of a running pill and the `now` line do not creep on each half-second repaint and a
/// scene stays the same across a 15-second window.
fn drawn_now(now: Instant, moves: bool) -> Instant {
    if moves {
        return now;
    }
    static ORIGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let origin = *ORIGIN.get_or_init(|| now);
    if now >= origin {
        let steps = now.duration_since(origin).as_secs() / STILL_STEP_SECS;
        origin + Duration::from_secs(steps * STILL_STEP_SECS)
    } else {
        let steps = origin.duration_since(now).as_secs().div_ceil(STILL_STEP_SECS);
        origin.checked_sub(Duration::from_secs(steps * STILL_STEP_SECS)).unwrap_or(now)
    }
}

/// How wide the card is in a window `window` points wide: the room that is left of the panel's edges, and no more than `CARD_MOST`.
fn card_width(window: f32) -> f32 {
    (window - 2.0 * PANEL_PAD).clamp(CARD_LEAST, CARD_MOST)
}

/// How wide the column of the lanes' labels is in a card `card_w` points wide: a tile alone under `WIDE_FROM`, else room for words.
fn label_for(card_w: f32) -> f32 {
    if card_w < WIDE_FROM { data::COMPACT_LABEL_PT } else { LABEL_W }
}

/// How many minutes the track holds in a window `window_w` points wide.
fn window_in(window_w: f32) -> u32 {
    let card = card_width(window_w);
    data::window_for(card, label_for(card))
}

/// How far back the Timeline looks, in the head of the card: "Last 40m", as plain text. Nothing is behind it (it is no menu of windows and
/// a click on it does nothing), so it is not drawn as a button, with a fill and round corners: a person who clicks what looks like one and
/// sees nothing happen decides that the Timeline is stuck.
fn window_words(window: u32, theme: Theme) -> Stateful<Div> {
    div()
        .id("timeline-window")
        .flex_none()
        .text_size(px(12.0))
        .text_color(theme.text_dim)
        .child(SharedString::from(format!("Last {}", crate::elapsed::span(u64::from(window) * 60))))
}

/// The name of a lane, as plain text, with no hand and no fill: a lane has nothing to open (a pill of it goes to its tab, and the chip that
/// asks has its own way), so its name is not drawn to be pressed.
fn lane_name(name: String, there: bool, theme: Theme) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_size(px(13.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(if there { theme.text } else { theme.text_faint })
        .child(SharedString::from(name))
}

/// What the header's count says of the panes that ask: `1 needs you`, `3 need you`. They are the words of every other count in the window
/// (`manager::Count`), so that the one place that knows when it is "needs" and when "need" is the one that says it.
fn asking_words(asking: usize) -> String {
    crate::manager::Count { asking, ..Default::default() }.words()
}

/// How many minutes lie between two words of the axis: five, and ten where five would be under 44 points apart.
fn tick_step(per_min: f32) -> u32 {
    if 5.0 * per_min < 44.0 { 10 } else { 5 }
}

/// The minutes before now that the axis says, each as far from the next as `step`: `[5, 10, 15, 20]` for `step` 5 and a window of 20.
fn ticks(window: u32, step: u32) -> Vec<u32> {
    (1..).map(|n| n * step.max(1)).take_while(|&mins| mins <= window).collect()
}

/// The look that a run's state has in every other list of agents (`rail_ui::tone` and `activity::state_word` are about this).
fn look_of(pill: Pill) -> rail::Look {
    match pill {
        Pill::Running => rail::Look::Working,
        Pill::Needs => rail::Look::Waiting,
        Pill::Done => rail::Look::Done,
        Pill::Failed => rail::Look::Error,
        Pill::Idle => rail::Look::Idle,
    }
}

/// The `(fill, ink)` of a pill in `state` when settled.
fn pill_colours(state: Pill, theme: &Theme) -> (Hsla, Hsla) {
    let raised = design::fill(theme, Tone::Raised);
    match state {
        // Grey from the text's own colour, not from the tone of the dot: that one is dimmer where motion is wanted, and a pill is no
        // lighter or darker for it.
        Pill::Running => (mix(raised, theme.text, 0.14), theme.text),
        Pill::Needs => (mix(raised, theme.waiting, 0.2), theme.warn),
        Pill::Failed => (mix(raised, theme.danger, 0.16), theme.danger),
        Pill::Done | Pill::Idle => (crate::theme::over(theme.chip, raised), theme.text_dim),
    }
}

/// Where a pill's look stands while it turns from one state into another: `mix` from 0.0 (all `from`) to 1.0 (all `to`), with the
/// blended `fill` and `ink`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Blend {
    mix: f32,
    fill: Hsla,
    ink: Hsla,
}

/// How long a pill takes to turn from `from` into `to`: amber to working 300 ms (`Dur::SLOWER`), working to done 200 ms (`Dur::SLOW`),
/// and anything to failed (or any other pair) at once.
fn turn_span(from: Pill, to: Pill) -> Duration {
    match (from, to) {
        (Pill::Needs, Pill::Running) => widgets::Dur::SLOWER,
        (Pill::Running, Pill::Done) => widgets::Dur::SLOW,
        _ => widgets::Dur::AT_ONCE,
    }
}

/// A pill's blended look `since` after its state changed from `from` to `to`: eased with `Curve::EASE_IN_OUT`, or at once when `moves` is
/// false or the transition is immediate (such as anything to `Pill::Failed`).
fn turn_of(from: Pill, to: Pill, since: Duration, moves: bool, theme: &Theme) -> Blend {
    let span = if moves { turn_span(from, to) } else { widgets::Dur::AT_ONCE };
    let (to_fill, to_ink) = pill_colours(to, theme);
    if span.is_zero() || since >= span || from == to {
        return Blend { mix: 1.0, fill: to_fill, ink: to_ink };
    }
    let (from_fill, from_ink) = pill_colours(from, theme);
    if since.is_zero() {
        return Blend { mix: 0.0, fill: from_fill, ink: from_ink };
    }
    let t = (since.as_secs_f32() / span.as_secs_f32()).clamp(0.0, 1.0);
    let way = widgets::Curve::EASE_IN_OUT.at(t);
    Blend {
        mix: way,
        fill: mix(from_fill, to_fill, way),
        ink: mix(from_ink, to_ink, way),
    }
}

/// How far a lane chip ("Needs you" / "Idle") has come in `since` it appeared: `Tempo::LEAVE` (200 ms `Curve::OUT_STRONG`, the Board's
/// `settle`), or `1.0` at once when `moves` is false.
fn chip_in(since: Duration, moves: bool) -> f32 {
    let tempo = widgets::Tempo::LEAVE;
    if !moves || since >= tempo.time {
        return 1.0;
    }
    if since.is_zero() {
        return 0.0;
    }
    let t = (since.as_secs_f32() / tempo.time.as_secs_f32()).clamp(0.0, 1.0);
    tempo.curve.at(t)
}

/// How much of a lane chip ("Needs you" / "Idle") remains `since` it began leaving: `Dur::FAST` (100 ms) on `Curve::OUT_STRONG`, or `0.0`
/// at once when `moves` is false.
fn chip_out(since: Duration, moves: bool) -> f32 {
    let span = widgets::Dur::FAST;
    if !moves || since >= span {
        return 0.0;
    }
    if since.is_zero() {
        return 1.0;
    }
    let t = (since.as_secs_f32() / span.as_secs_f32()).clamp(0.0, 1.0);
    1.0 - widgets::Tempo::LEAVE.curve.at(t)
}

/// How far a new pill and its hand-off link have faded in together `since` they arrived: `Tempo::ARRIVE` (150 ms `Curve::OUT_QUINT`), or
/// `1.0` at once when `moves` is false.
fn pill_in(since: Duration, moves: bool) -> f32 {
    let tempo = widgets::Tempo::ARRIVE;
    if !moves || since >= tempo.time {
        return 1.0;
    }
    if since.is_zero() {
        return 0.0;
    }
    let t = (since.as_secs_f32() / tempo.time.as_secs_f32()).clamp(0.0, 1.0);
    tempo.curve.at(t)
}

/// What a lane of this state says in its chip beside the name, if anything: an agent that ended its turn well is `Done` and one that has
/// said nothing, with no turn behind it, is `Idle`; one that asks is the one that needs the person, and one whose last run went wrong
/// says `Failed`. Each is the word that every other list of agents has for the state (`look_of(..).word()`), never a word of its own: a
/// finished agent was `Idle` here and `Done` in the Sessions list (S3-6). A lane that is at work says nothing, its bar does.
fn lane_chip(state: Pill) -> Option<&'static str> {
    match state {
        Pill::Running => None,
        Pill::Idle | Pill::Done | Pill::Needs | Pill::Failed => Some(look_of(state).word()),
    }
}

/// The line of a lane once its chip has said how the lane stands: under a `Failed` chip, `Failed: lint: 14 errors` is `lint: 14 errors`, as
/// the room under a name is two dozen letters and the word is not said twice. A line that begins with another word, or says nothing but
/// that word, is as it was.
fn under_its_chip(line: String, chip: Option<&str>) -> String {
    match chip.and_then(|word| line.strip_prefix(word)).and_then(|rest| rest.strip_prefix(": ")) {
        Some(rest) if !rest.trim().is_empty() => rest.to_string(),
        _ => line,
    }
}

/// The glyph of what a call is.
fn verb_icon(verb: Verb) -> &'static str {
    match verb {
        Verb::Think => assets::THINK,
        Verb::Read => assets::FILE_TEXT,
        Verb::Search => assets::SEARCH,
        Verb::Fetch => assets::GLOBE,
        Verb::Run => assets::PROMPT,
        Verb::Edit => assets::PENCIL,
        Verb::Agent => assets::BOT,
        Verb::Other => assets::WRENCH,
    }
}

/// The two things an agent did most in its turn, most first (thinking is no call, and is not told): of two done as often, editing before
/// running before reading before searching before fetching before starting an agent before the rest.
fn verbs_of(tally: &crate::activity::Tally) -> Vec<Verb> {
    let mut counted = [
        (Verb::Edit, tally.edited),
        (Verb::Run, tally.ran),
        (Verb::Read, tally.read),
        (Verb::Search, tally.searched),
        (Verb::Fetch, tally.fetched),
        (Verb::Agent, tally.agents),
        (Verb::Other, tally.other),
    ];
    counted.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
    counted.into_iter().filter(|&(_, count)| count > 0).take(2).map(|(verb, _)| verb).collect()
}

/// What of a pill that is `width` points wide is drawn: how many of its `verbs` (at most two), whether the dot of a run that is going on
/// stands in it, whether a glyph of how it ended does where there is no verb to say what it did, and whether the words of its title do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Parts {
    verbs: usize,
    dot: bool,
    glyph: bool,
    text: bool,
}

fn parts_of(width: f32, text_fits: bool, running: bool, verbs: usize) -> Parts {
    let inner = (width - 2.0 * PILL_PAD).max(0.0);
    let dot = running;
    let lead = if dot { DOT + PILL_GAP } else { 0.0 };
    let mut shown = verbs.min(2);
    while shown > 0 && lead + shown as f32 * (GLYPH + PILL_GAP) - PILL_GAP > inner {
        shown -= 1;
    }
    let glyph = !dot && shown == 0;
    let used = lead + shown as f32 * (GLYPH + PILL_GAP) + if glyph { GLYPH + PILL_GAP } else { 0.0 };
    Parts { verbs: shown, dot, glyph, text: text_fits && inner - used >= TEXT_ROOM }
}

/// The masks over the left end of a pill that lies from `x0` to `x1` along the track, as `(from, width, alpha_at_from, alpha_at_to, over)`
/// in the points of the pill: the card's colour taken over it, whole at the left edge of the track and gone `zone` points in (over the words
/// too: the run goes on out of sight), and whole at the open edge of a run whose start is not known and gone `OPEN_FADE` points in (under
/// the words: they are the run's own). A mask, not a clip: the pill has no edge there.
fn fades(x0: f32, x1: f32, open_left: bool, zone: f32) -> Vec<(f32, f32, f32, f32, bool)> {
    let mut out = Vec::new();
    if x0 < zone {
        let to = x1.min(zone);
        out.push((0.0, to - x0, 1.0 - x0 / zone, 1.0 - to / zone, true));
    }
    if open_left {
        out.push((0.0, ((x1 - x0) * 0.4).min(OPEN_FADE), 1.0, 0.0, false));
    }
    out
}

/// The way a hand-off goes from the end of one run to the start of another: a stub out of the first pill, a drop to the other lane, and
/// a stub into the second pill. Where the second begins before the first ends the drop is right of the first's end and there is no stub.
fn link_path(from: (f32, f32), to: (f32, f32)) -> Vec<(f32, f32)> {
    let across = if to.0 >= from.0 { (from.0 + to.0) / 2.0 } else { from.0 + 4.0 };
    let mut path = vec![from, (across, from.1), (across, to.1)];
    if to.0 > across {
        path.push(to);
    }
    path
}

/// The dashes of a line of horizontal and vertical stretches through `points`, as `(x, y, width, height)`: a point thick, `DASH` long,
/// with a gap as long between them.
fn dashes(points: &[(f32, f32)]) -> Vec<(f32, f32, f32, f32)> {
    let mut out = Vec::new();
    for pair in points.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        if (y0 - y1).abs() < f32::EPSILON {
            let (from, to) = (x0.min(x1), x0.max(x1));
            let mut x = from;
            while x < to {
                out.push((x, y0 - 0.5, DASH.min(to - x), 1.0));
                x += 2.0 * DASH;
            }
        } else {
            let (from, to) = (y0.min(y1), y0.max(y1));
            let mut y = from;
            while y < to {
                out.push((x0 - 0.5, y, 1.0, DASH.min(to - y)));
                y += 2.0 * DASH;
            }
        }
    }
    out
}

/// Where along the track the veil of what the window does not remember ends: the moment of the oldest line the feeds kept. None when
/// nothing was cut, or when it is before the track begins.
fn veil_edge(timeline: &Timeline, per_min: f32) -> Option<f32> {
    let kept = timeline.memory_from?;
    let ago = timeline.now.checked_duration_since(kept).unwrap_or_default().as_secs_f32() / 60.0;
    let x = (timeline.window as f32 - ago) * per_min;
    (x > 0.5).then_some(x)
}

/// The product as the second line of a lane says it: what an agent calls itself ("Claude Code") as it is, and the plain word of a seat
/// ("claude") by the name of the product.
fn product_words(mark: &str) -> String {
    match mark.to_ascii_lowercase().as_str() {
        "claude" => "Claude Code".to_string(),
        "codex" => "Codex".to_string(),
        "cursor" => "Cursor Agent".to_string(),
        "opencode" => "OpenCode".to_string(),
        "gemini" => "Gemini CLI".to_string(),
        _ if mark.chars().any(|ch| ch.is_uppercase() || ch.is_whitespace()) => mark.to_string(),
        _ => {
            let mut letters = mark.chars();
            letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
        }
    }
}

// ---- the card of a pill -------------------------------------------------------------------------------------------------

/// The most characters of a line of a pill's card, its bullet with them: a line is not wrapped, and a card is no wider than a tooltip.
const HOVER_LINE: usize = 44;

/// The title of a pill's card: "Writer · Working · 16m": the name, how the run stood (in the words every list of agents uses) and how
/// long it lasted. A run whose start was not told has no length to say and says how long ago it ended.
fn hover_title(name: &str, pill: Pill, lasted: Option<u64>, ended_ago: Option<u64>) -> String {
    let when = match (lasted, ended_ago) {
        (Some(secs), _) => crate::elapsed::span(secs),
        (None, Some(secs)) => crate::elapsed::ago(secs),
        (None, None) => String::new(),
    };
    [name.to_string(), look_of(pill).word().to_string(), when].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")
}

/// The lines under the title, two at most and each one line (`widgets::tip_words`: a newline is a space in a tooltip, so the two lines
/// are the card's own): the last two steps of an agent that has told them, the older first; else how long ago the run ended (what the
/// foot of a card of the Board says) and what it said last.
fn hover_lines(steps: &[String], foot: Option<String>, said: Option<&str>) -> Vec<String> {
    let told: Vec<String> = if steps.is_empty() {
        foot.into_iter().chain(said.map(str::to_string)).collect()
    } else {
        steps[steps.len().saturating_sub(2)..].to_vec()
    };
    told.iter()
        .map(|line| widgets::tip_words(line, HOVER_LINE - 2))
        .filter(|line| !line.is_empty())
        .take(2)
        .map(|line| format!("\u{2022} {line}"))
        .collect()
}

/// What shows beside a pill that is rested on: the box of a tooltip (`widgets::tip_box`, which is where it gets its look, its place
/// and its width) with the title for its label and one line more than a tooltip has under it.
struct HoverCard {
    title: SharedString,
    lines: Vec<SharedString>,
    theme: Theme,
}

impl Render for HoverCard {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let most = widgets::tip_most(f32::from(crate::scale::viewport(window).width));
        let ink = widgets::tip_hint(self.theme);
        let mut lines = self.lines.iter();
        let first = lines.next().cloned();
        let card = widgets::tip_box(self.theme, self.title.clone(), first, None, false, most).children(lines.map(|line| {
            div().min_w_0().truncate().text_size(px(11.5)).line_height(px(16.0)).text_color(ink).child(line.clone())
        }));
        div().p(px(widgets::TIP_GAP)).child(card)
    }
}

// ---- the story that a picture of the Timeline tells --------------------------------------------------------------------

/// Which story a run that takes pictures draws in place of the window's own agents, when it says so: the clip's four lanes
/// (`CURSIO_TIMELINE_SAMPLE=1`), or the same with a part of the past that was not kept (`kept`). Read once, and only by a run that
/// takes deterministic pictures (`widgets::deterministic_clock`): the app of a person never draws a story, and a build without
/// `offscreen` has no story at all (so no stand-in of this function is kept there to be dead code).
#[cfg(feature = "offscreen")]
fn story() -> Option<&'static str> {
    static WORD: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    WORD.get_or_init(|| {
        widgets::deterministic_clock()
            .then(|| std::env::var("CURSIO_TIMELINE_SAMPLE").ok().filter(|word| !word.is_empty() && word != "0"))
            .flatten()
    })
    .as_deref()
}

/// What the runs of the story did (the data keeps no calls of a run that has ended), by lane and run.
#[cfg(feature = "offscreen")]
fn story_verbs(lane: usize, run: usize) -> Vec<Verb> {
    match (lane, run) {
        (0, 0) => vec![Verb::Search, Verb::Fetch],
        (0, 1) => vec![Verb::Read, Verb::Search],
        (1, 1) => vec![Verb::Edit, Verb::Read],
        (3, 0) => vec![Verb::Run],
        _ => Vec::new(),
    }
}

/// What the agents of the story did last (a window keeps the steps of its own agents), by lane and run: the two runs that go on.
#[cfg(feature = "offscreen")]
fn story_steps(lane: usize, run: usize) -> Vec<String> {
    match (lane, run) {
        (0, 1) => vec!["Read 14 interview notes".to_string(), "Grouping quotes by theme".to_string()],
        (2, 0) => vec!["Read the diff of the public API".to_string(), "Asked whether to approve the change".to_string()],
        _ => Vec::new(),
    }
}

impl Workspace {
    /// The agents as seats, in the order of every list of agents (a family under its head, what asks first: `family::lines`), with the panes
    /// that an agent began under it whether or not the person folded them away in the Sessions panel: a lane for each.
    fn timeline_seats(&self, agents: &[rail::Agent], trim_secs: u64, titles: &[String]) -> Vec<Seat> {
        let look_of = |agent: &rail::Agent| {
            let standing = (agent.key.0 == self.machine).then(|| self.queue_view.get(&agent.key.1)).flatten();
            rail::look_by_queue(agent.look, standing)
        };
        let panes: Vec<family::Pane> = agents
            .iter()
            .map(|agent| family::Pane {
                parent: rail::parent_of(&agent.key).and_then(|parent| agents.iter().position(|other| other.key == parent)),
                look: look_of(agent),
                here: true,
                opened: Some(true),
            })
            .collect();
        family::lines(&panes)
            .into_iter()
            .map(|line| {
                let agent = &agents[line.at];
                Seat {
                    key: agent.key.clone(),
                    name: self.lane_name(agent, agents, titles),
                    mark: agent.name.clone(),
                    seat: agent.seat.clone(),
                    place: agent.place.clone(),
                    state: Pill::from_agent_state(look_of(agent).state()),
                    for_secs: agent.for_secs.saturating_sub(trim_secs),
                    task: agent.task.clone(),
                    model: None,
                    outside: false,
                }
            })
            .collect()
    }

    /// Which pane of this window a lane's `Seat` came from: `None` when the agent is gone, runs outside Cursio, is on
    /// another computer, or has no live pane in a tab here.
    fn timeline_pane(&self, lane: &Lane, agents: &[rail::Agent], cx: &gpui_kit::App) -> Option<PaneId> {
        if lane.key.0 != self.machine || lane.key.1 == rail::UNREACHABLE || elsewhere::is_elsewhere(lane.key.1) {
            return None;
        }
        if agents
            .iter()
            .find(|agent| agent.key == lane.key)
            .is_some_and(|agent| agent.outside.is_some() || agent.gone.is_some())
        {
            return None;
        }
        let id = lane.key.1;
        let pane = self.panes.get(&id)?;
        let terminal = pane.terminal.read(cx);
        if terminal.exited.is_some() || terminal.lost {
            return None;
        }
        self.tabs.iter().any(|tab| tab.root.contains(id)).then_some(id)
    }

    /// What a lane says under its name (`data::lane_second_line`): for a lane whose tab no person named, the line that the Board's card
    /// tells of its agent (`pane_told`, without the word that the chip has said: `under_its_chip`), else the folder it works in; for one
    /// that was named, what the agent is. A lane that is no pane of this window (the story, an agent that is gone) has no card to tell it.
    /// The name that the strip chose for a tab that no person named (what its agent was asked) is no name given, so it does not take the
    /// line from the task: the line says what the agent is at beside it.
    fn lane_second(
        &self,
        lane: &Lane,
        agent: Option<&rail::Agent>,
        pane: Option<PaneId>,
        overview: &Overview,
        agents: &[rail::Agent],
        cx: &gpui_kit::App,
    ) -> String {
        let product = lane.model.clone().unwrap_or_else(|| agent.map_or_else(|| product_words(&lane.mark), |agent| agent.name.clone()));
        let told = pane.and_then(|pane| self.pane_told(pane, agents, overview, cx)).map(|line| under_its_chip(line, lane_chip(lane.state)));
        let unnamed = lane.key.0 == self.machine
            && self.own_name(lane.key.1).is_none()
            && self.tabs.iter().find(|tab| tab.root.contains(lane.key.1)).is_some_and(|tab| tabs::non_empty(tab.name.as_deref()).is_none());
        let name = if unnamed { product.as_str() } else { lane.name.as_str() };
        data::lane_second_line(name, &product, told.as_deref(), lane.place.as_deref())
    }

    /// What a lane is called: what the tab strip calls its tab (`titles`, from `tab_titles`: the name the tab was given by the person or
    /// by `agent start --name`, and for tabs of one name what each was asked), when the tab holds this one agent, so that three Threads of one
    /// agent are three lanes with three names. A tab of several agents has one name for all of them, which would call its lanes alike: such a
    /// lane says the name the tab was given, else what the agent is.
    fn lane_name(&self, agent: &rail::Agent, agents: &[rail::Agent], titles: &[String]) -> String {
        let pane = agent.key.1;
        // A pane that stands beside its parent shares the tab but not the name: it says what it was started with (`own_name`).
        if let Some(own) = (agent.key.0 == self.machine).then(|| self.own_name(pane)).flatten() {
            return own.to_string();
        }
        let at = if agent.key.0 == self.machine { self.tabs.iter().position(|tab| tab.root.contains(pane)) } else { None };
        if let Some(ix) = at {
            let alone = agents.iter().filter(|other| other.key.0 == self.machine && self.tabs[ix].root.contains(other.key.1)).count() == 1;
            if let Some(title) = titles.get(ix).filter(|_| alone) {
                return title.clone();
            }
        }
        let named = at.and_then(|ix| tabs::non_empty(self.tabs[ix].name.as_deref()));
        named.unwrap_or(agent.title()).to_string()
    }

    /// What there is to draw: the lanes of the agents with the runs the feeds of the managers remember, or the story when a run that takes
    /// pictures asks for it; and whether it is the story (a lane of it is no pane of this window, and is drawn as one).
    fn timeline_model(&self, agents: &[rail::Agent], window: u32, cx: &gpui_kit::App) -> (Timeline, bool) {
        let raw_now = widgets::now();
        let now = drawn_now(raw_now, widgets::moves());
        #[cfg(feature = "offscreen")]
        if let Some(word) = story() {
            let mut story = Timeline::sample(now);
            story.window = window;
            if word == "kept" {
                story.memory_from = now.checked_sub(Duration::from_secs(30 * 60));
            } else if word == "answer" {
                static ANSWERED_AT: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
                let at = *ANSWERED_AT.get_or_init(|| raw_now);
                if let Some(run) = story.lanes.get_mut(0).and_then(|lane| lane.runs.get_mut(1)) {
                    run.state_since = Some(at);
                }
            }
            return (story, true);
        }
        let trim_secs = raw_now.saturating_duration_since(now).as_secs();
        let seats = self.timeline_seats(agents, trim_secs, &self.tab_titles(agents, cx));
        let feeds: Vec<(data::Key, Vec<crate::manager::Told>)> = agents
            .iter()
            .filter(|agent| {
                agent.key.0 == self.machine
                    && (self.session.is_manager(agent.key.1) || !self.session.children_of(agent.key.1).is_empty())
            })
            .map(|agent| (agent.key.clone(), self.session.feed_of(agent.key.1)))
            .collect();
        let feeds: Vec<(data::Key, &[crate::manager::Told])> = feeds.iter().map(|(key, told)| (key.clone(), told.as_slice())).collect();
        (Timeline::build(now, &seats, &feeds, window), false)
    }

    /// The Timeline, in the scroll area of the overview.
    pub(super) fn render_timeline(&self, viewport: (f32, f32), overview: &Overview, agents: &[rail::Agent], win: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let card_w = card_width(viewport.0);
        let label_w = label_for(card_w);
        let window = data::window_for(card_w, label_w);
        let raw_now = widgets::now();
        let moves = widgets::moves();
        let (model, story) = self.timeline_model(agents, window, cx);
        let track_room = (card_w - label_w - data::TRACK_GUTTER_PT).max(MIN_TRACK);
        let track_w = (window as f32 * data::PX_PER_MIN).min(track_room);
        let per_min = track_w / window as f32;
        let mut placed = model.layout(track_w, per_min);
        for i in 0..placed.len() {
            let (lane_idx, run_idx) = (placed[i].lane, placed[i].run);
            let run = &model.lanes[lane_idx].runs[run_idx];
            if run.state == Pill::Needs && run.ended.is_none() && placed[i].x1 - placed[i].x0 < ASK_PILL_MIN {
                let prev_x1 = placed[..i]
                    .iter()
                    .rev()
                    .find(|prev| prev.lane == lane_idx)
                    .map_or(0.0, |prev| (prev.x1 + 4.0).min(placed[i].x1));
                placed[i].x0 = (placed[i].x1 - ASK_PILL_MIN).max(prev_x1);
            }
        }
        let track_x = PAD + label_w + GAP;
        let raised = design::fill(&theme, Tone::Raised);
        let turns = overview.timeline.record_turns(&model.lanes, raw_now);
        let chips = overview.timeline.record_chips(&model.lanes, raw_now);
        let arrivals = overview.timeline.record_arrivals(&model.lanes, &turns, raw_now);
        let frame = Frame { now: model.now, raw_now, moves, story, keyed: overview.timeline.at.get().filter(|_| !overview.on_a_button.get()), turns, chips, arrivals };
        let moving = frame.moving(&model.lanes);

        probe::forget_named("timeline-needs");
        probe::forget_named("timeline-answer-");
        probe::forget_named("timeline-name-");
        probe::forget_named("timeline-line-");

        // Which `PaneId` each lane's `Seat` came from (`None` when gone or outside Cursio), and where each pill lies for the keys.
        let lane_panes: Vec<Option<PaneId>> = model
            .lanes
            .iter()
            .map(|lane| if story { None } else { self.timeline_pane(lane, agents, cx) })
            .collect();
        let mut drawn: Vec<Vec<Drawn>> = vec![Vec::new(); model.lanes.len()];
        for place in &placed {
            let lane = &model.lanes[place.lane];
            let run = &lane.runs[place.run];
            let asks = run.state == Pill::Needs && run.ended.is_none();
            drawn[place.lane].push((lane_panes[place.lane], (place.x0 + place.x1) / 2.0, asks));
        }
        overview.timeline.window.set(window);
        *overview.timeline.panes.borrow_mut() = lane_panes.clone();
        *overview.timeline.drawn.borrow_mut() = drawn;

        let said_of_all = RefCell::new(Vec::with_capacity(model.lanes.len()));
        // Where the first lane has the words of the veil at the left of its track, a line of its label has no room to run on over it.
        let veil_words = veil_edge(&model, per_min).is_some_and(|edge| edge.min(track_w) >= VEIL_WORDS_FROM);
        let rows: Vec<gpui_kit::AnyElement> = model
            .lanes
            .iter()
            .enumerate()
            .map(|(i, lane)| {
                let agent = agents.iter().find(|agent| agent.key == lane.key);
                let pane = lane_panes[i];
                let second = self.lane_second(lane, agent, pane, overview, agents, cx);
                let run_on = spill::run_on(i, track_w, &placed, &model.links, veil_words);
                let (label, said) = self.lane_label((i, lane, second), (agent, pane), (label_w, run_on), &frame, win, cx);
                said_of_all.borrow_mut().push(said);
                let pills: Vec<gpui_kit::AnyElement> = placed
                    .iter()
                    .filter(|place| place.lane == i)
                    .map(|place| self.timeline_pill(i, lane, place, pane, &frame, cx))
                    .collect();
                let track = div().relative().flex_none().w(px(track_w)).h(px(LANE_H)).children(pills);
                let row = div()
                    .id(("timeline-lane", i))
                    .relative()
                    .flex_none()
                    .w_full()
                    .h(px(LANE_H))
                    .px(px(PAD))
                    .flex()
                    .items_center()
                    .gap(px(GAP))
                    .child(label)
                    .child(track)
                    // The hairline between lanes, in the lane's own height.
                    .when(i + 1 < model.lanes.len(), |row| {
                        row.child(div().absolute().left(px(PAD)).right(px(PAD)).bottom_0().child(design::divider(&theme, Tone::Raised)))
                    });
                probe::named(row, move || format!("timeline-lane-{}", i + 1)).into_any_element()
            })
            .collect();
        *overview.timeline.said.borrow_mut() = said_of_all.into_inner();

        // The guides of the minutes run through all the lanes, under the pills; the veil of what was not kept lies under them too.
        let step = tick_step(per_min);
        let guide = mix(raised, theme.text, 0.035);
        let guides = div().absolute().top_0().bottom_0().left(px(track_x)).w(px(track_w)).children(ticks(window, step).into_iter().map(|mins| {
            div().absolute().top_0().bottom_0().left(px(track_w - mins as f32 * per_min)).w(px(1.0)).bg(guide)
        }));
        let veil = veil_edge(&model, per_min).map(|edge| {
            // A flat shade a little from the card's own, that lets go of the track over its last 24 points instead of ending in a line.
            let shade = mix(raised, theme.text, 0.06);
            let edge = edge.min(track_w);
            let soft = edge.min(VEIL_SOFT);
            let (clear, shade) = (Hsla { a: 0.0, ..shade }, Hsla { a: 1.0, ..shade });
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(track_x))
                .w(px(edge))
                .overflow_hidden()
                .child(div().absolute().top_0().bottom_0().left_0().w(px(edge - soft)).bg(shade))
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(px(edge - soft))
                        .w(px(soft))
                        .bg(gpui_kit::linear_gradient(90.0, gpui_kit::linear_color_stop(shade, 0.0), gpui_kit::linear_color_stop(clear, 1.0))),
                )
                // The words are only said where there is room for some of them: a veil of a few minutes is a shade.
                .when(edge >= VEIL_WORDS_FROM, |veil| {
                    // The words are in a box of a width of its own, which is what makes a line of them wrap.
                    veil.child(
                        div()
                            .absolute()
                            .top_0()
                            .left(px(VEIL_PAD))
                            .w(px(edge - soft - 2.0 * VEIL_PAD))
                            .h(px(LANE_H))
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .child(div().w_full().text_size(px(11.0)).line_height(px(13.0)).text_color(theme.text_faint).child("older runs are not kept")),
                    )
                })
        });
        let links = model.links.iter().filter_map(|link| {
            let from = placed.iter().find(|place| (place.lane, place.run) == link.from)?;
            let to = placed.iter().find(|place| (place.lane, place.run) == link.to)?;
            let (a, b) = (
                (track_x + from.x1, link.from.0 as f32 * LANE_H + LANE_H / 2.0),
                (track_x + to.x0, link.to.0 as f32 * LANE_H + LANE_H / 2.0),
            );
            let arrived_at = frame
                .arrivals
                .get(link.to.0)
                .and_then(|la| la.get(link.to.1))
                .copied()
                .unwrap_or(frame.raw_now);
            let alpha = pill_in(frame.raw_now.saturating_duration_since(arrived_at), frame.moves);
            Some((link_path(a, b), alpha))
        });
        let dash_colour = mix(raised, theme.text_faint, 0.7);
        let hand_offs = div().absolute().top_0().left_0().size_full().children(
            links
                .flat_map(|(path, alpha)| dashes(&path).into_iter().map(move |dash| (dash, alpha)))
                .map(|((x, y, w, h), alpha)| {
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .w(px(w))
                        .h(px(h))
                        .bg(dash_colour)
                        .when(alpha < 1.0, |dash| dash.opacity(alpha))
                }),
        );
        let lanes = div()
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .child(guides)
            .children(veil)
            .children(rows)
            .child(hand_offs)
            .when(model.lanes.is_empty(), |lanes| {
                lanes.child(
                    div().h(px(LANE_H)).px(px(PAD)).flex().items_center().text_size(px(12.0)).text_color(theme.text_faint).child("No agent has run here yet"),
                )
            });

        // The head says the bar's number (`Head`): the chip goes to the next tab that wants a look, and those are the tabs that the bar counts.
        let bar = if story { Alerts::default() } else { self.board_alerts(agents, cx) };
        let head_says = Head::of(&model, story, &lane_panes, bar);
        let any_asking_there = head_says.live;
        let counts_el = if let Some(needs_words) = head_says.chip().map(SharedString::from) {
            let rest_words = head_says.before_chip().map(SharedString::from);
            let dot_colour = if any_asking_there { theme.waiting } else { theme.text_faint };
            let text_colour = if any_asking_there { theme.warn } else { theme.text_faint };
            let hover_bg = mix(raised, theme.waiting, 0.14);
            let group = SharedString::from("timeline-needs-group");
            let drawn = div()
                .h(px(NEEDS_H))
                .flex_none()
                .px(px(5.0))
                .rounded(px(design::R_SMALL))
                .flex()
                .items_center()
                .gap(px(5.0))
                .text_size(px(12.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(text_colour)
                .when(any_asking_there, |chip| chip.group_hover(group.clone(), move |style| style.bg(hover_bg)))
                .child(div().size(px(6.0)).rounded_full().bg(dot_colour))
                .child(needs_words.clone());
            let mut btn = found_in_a_box("timeline-needs", NEEDS_H).child(drawn);
            if any_asking_there {
                let (tip_title, tip_line) = head_says.tip();
                btn = btn.group(group).cursor_pointer().tooltip(widgets::tip_with(tip_title.to_string(), tip_line.to_string(), theme));
                if !story {
                    btn = btn
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.timeline_needs_next(window, cx);
                        }));
                }
            } else {
                btn = btn
                    .opacity(INERT_OPACITY)
                    .tooltip(widgets::tip_with(needs_words.to_string(), NOT_IN_PANE_TIP.to_string(), theme));
            }
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(design::XS))
                .children(rest_words.map(|words| div().flex_none().text_size(px(12.0)).text_color(theme.text_dim).child(words)))
                .child(probe::named(btn, || "timeline-needs".to_string()))
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.0))
                .text_color(theme.text_dim)
                .child(SharedString::from(head_says.words()))
                .into_any_element()
        };

        let head = div()
            .h(px(CARD_HEAD))
            .flex_none()
            .px(px(PAD))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(glyph(assets::HISTORY, 16.0, theme.text_dim))
            .child(div().flex_none().text_size(px(13.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child("Timeline"))
            .child(counts_el)
            .child(probe::named(window_words(window, theme), || "timeline-window".to_string()));

        let axis = div().relative().flex_none().w_full().h(px(AXIS_H)).child(
            div()
                .absolute()
                .top_0()
                .left(px(track_x))
                .w(px(track_w))
                .h_full()
                .children(ticks(window, step).into_iter().map(|mins| {
                    div()
                        .absolute()
                        .top_0()
                        .h_full()
                        .left(px(track_w - mins as f32 * per_min - 22.0))
                        .w(px(44.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.0))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(format!("\u{2212}{}", crate::elapsed::span(u64::from(mins) * 60))))
                }))
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .h_full()
                        .left(px(track_w - 16.0))
                        .w(px(32.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .h(px(16.0))
                                .px(px(6.0))
                                .flex()
                                .items_center()
                                .rounded(px(design::R_SMALL))
                                .bg(theme.chip)
                                .text_size(px(10.5))
                                .text_color(theme.text_dim)
                                .child("now"),
                        ),
                ),
        );

        let card = div()
            .w(px(card_w))
            .flex_none()
            .flex()
            .flex_col()
            .rounded(px(design::R_PANEL))
            .tone(&theme, Tone::Raised)
            .child(head)
            .child(div().px(px(PAD)).child(design::divider(&theme, Tone::Raised)))
            .child(axis)
            .child(lanes)
            .child(div().h(px(PAD)).flex_none());
        // What a pill is is on the pill itself, when it is rested on (`HoverCard`), and a Thread's pill is a click away from its thread: two
        // sentences under the card said it twice, at the foot of a page that is mostly the card.
        let page = div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(design::XS))
            .pb(px(PANEL_PAD))
            .child(probe::named(card, || "timeline-card".to_string()))
            .when(moving && !widgets::step_mode(), |wrap| {
                wrap.child(gpui_kit::canvas(|_, window, _| window.request_animation_frame(), |_, _, _, _| {}).size(px(0.0)))
            });
        probe::named(page, || "timeline-page".to_string()).into_any_element()
    }

    /// What names a lane: the tile of the agent, and, where there is room for it, its name, and under it the chip for how it stands (when
    /// it has one) and `second`: what it is, or for a lane that was never named what it is at (`lane_second_line`). Under 640 points it is
    /// the tile alone, and the tile says the name and the second line when it is rested on. `run_on` is how many design points past its column
    /// the second line may run over the lane's own empty track (`spill::run_on`): a question that fills the column and more is read whole there.
    fn lane_label(
        &self,
        (i, lane, second): (usize, &Lane, String),
        (agent, pane): (Option<&rail::Agent>, Option<PaneId>),
        (label_w, run_on): (f32, f32),
        frame: &Frame,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> (gpui_kit::AnyElement, Said) {
        let theme = self.theme;
        let compact = label_w < LABEL_W;
        let there = frame.story || pane.is_some();
        let (face, tint) = match agent {
            Some(agent) => (own_face(Some(agent), false), agent.tint()),
            None => (
                crate::mark::auto_logo(&lane.mark).map(widgets::Face::Logo).unwrap_or_else(|| widgets::Face::Initials(rail::monogram(&lane.name))),
                widgets::Tint { rgb: crate::mark::auto_rgb(&lane.mark), chosen: false },
            ),
        };
        let tile = widgets::brand_tile(TILE, design::R_SMALL, tint, face, None, theme);
        if compact {
            let hint = if there { second } else { NOT_IN_PANE_TIP.to_string() };
            let said = Said { name: None, line: None, tip: Some((lane.name.clone(), hint.clone())) };
            let tile = div()
                .id(("timeline-tile", i))
                .flex_none()
                .w(px(label_w))
                .flex()
                .items_center()
                .when(!there, |tile| tile.opacity(INERT_OPACITY))
                .child(tile)
                .tooltip(widgets::tip_with(lane.name.clone(), hint, theme))
                .into_any_element();
            return (tile, said);
        }
        let (chip_state, going_out, chip_at) = frame
            .chips
            .get(i)
            .copied()
            .unwrap_or((lane_chip(lane.state).map(|_| lane.state), false, frame.raw_now));
        let since = frame.raw_now.saturating_duration_since(chip_at);
        let chip_alpha = if going_out { chip_out(since, frame.moves) } else { chip_in(since, frame.moves) };
        let chip_word = chip_state.and_then(lane_chip).filter(|_| chip_alpha > 0.0);
        let chip = chip_word.map(|word| {
            let raised = design::fill(&theme, Tone::Raised);
            let shown = chip_state.unwrap_or(lane.state);
            let is_needs = shown == Pill::Needs;
            let (fill, ink) = match (shown, there) {
                (Pill::Needs, true) => (mix(raised, theme.waiting, 0.2), theme.warn),
                (Pill::Needs, false) => (theme.chip, theme.text_faint),
                // What went wrong is in the danger tone wherever the lane lies: it is no button that a pane away cannot answer.
                (Pill::Failed, _) => pill_colours(Pill::Failed, &theme),
                _ => (theme.chip, theme.text_dim),
            };
            let alpha = if is_needs && !there { chip_alpha * INERT_OPACITY } else { chip_alpha };
            let hover_bg = mix(raised, theme.waiting, 0.28);
            let group = SharedString::from(format!("timeline-chip-group-{i}"));
            let drawn = div()
                .flex_none()
                .h(px(LANE_CHIP_H))
                .px(px(CHIP_PAD))
                .flex()
                .items_center()
                .rounded_full()
                .bg(fill)
                .text_size(px(11.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(ink)
                .when(alpha < 1.0, |chip| chip.opacity(alpha))
                .when(is_needs && there, |chip| chip.group_hover(group.clone(), move |style| style.bg(hover_bg)))
                .child(word);
            let mut el = found_in_a_box(("timeline-chip", i), LANE_CHIP_H).child(drawn);
            if is_needs {
                if there {
                    el = el
                        .group(group)
                        .cursor_pointer()
                        .tooltip(widgets::tip_with(board::Act::Answer.label().to_string(), "Go to the question that waits".to_string(), theme));
                    if let Some(pane_id) = pane {
                        el = el
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.timeline_answer(pane_id, window, cx);
                            }));
                    }
                } else {
                    el = el.tooltip(widgets::tip_with(word.to_string(), NOT_IN_PANE_TIP.to_string(), theme));
                }
            }
            if lane.state == Pill::Needs {
                let lane_no = i + 1;
                probe::named(el, move || format!("timeline-needs-{lane_no}")).into_any_element()
            } else {
                el.into_any_element()
            }
        });
        // What each line of the label has to be set in, worked out in the real points that the layout lays it out in: the column beside the tile
        // for the name, and under the chip what the column keeps after the chip and the gap behind it. A line that has less than it needs is
        // not left to the layout to cut anywhere: it is cut here at its last whole word that fits (`fit::tail`), and the tooltip of the
        // lane, the one that the tile of a narrow lane has, holds all of it.
        let column = lens(label_w) - lens(TILE) - lens(design::SM) - LABEL_EDGE;
        let chip_took = chip_word.map_or(0.0, |word| 2.0 * lens(CHIP_PAD) + fit::width(window, word, 11.0, gpui_kit::FontWeight::MEDIUM) + lens(design::XS));
        let name_cut = fit::tail(&lane.name, column, |text| fit::width(window, text, 13.0, gpui_kit::FontWeight::MEDIUM));
        // The line has the room under its name after the chip, and, where nothing is drawn on the lane's track beside it, that track too.
        let room = column - chip_took;
        let line_room = room + lens(run_on);
        let line_wide = |text: &str| fit::width(window, text, 11.5, gpui_kit::FontWeight::NORMAL);
        let line_cut = fit::tail(&second, line_room, line_wide);
        let runs_on = run_on > 0.0 && line_wide(&second) > room;
        let said = Said {
            name: Some(name_cut.clone().unwrap_or_else(|| lane.name.clone())),
            line: Some(line_cut.clone().unwrap_or_else(|| second.clone())),
            tip: (name_cut.is_some() || line_cut.is_some()).then(|| (lane.name.clone(), second.clone())),
        };
        let tip_of = |cut: bool| said.tip.clone().filter(|_| cut).map(|(label, hint)| widgets::tip_with(label, hint, theme));
        let name = lane_name(said.name.clone().unwrap_or_default(), there, theme)
            .id(("timeline-name", i))
            .when_some(tip_of(name_cut.is_some()), |name, tip| name.tooltip(tip));
        let line = div()
            .id(("timeline-line", i))
            // A line that runs on is as wide as the room that it measured, over the column's edge and over the track: the box is where its
            // words are. The others fill what the chip leaves.
            .when(runs_on, |line| line.flex_none().w(crate::scale::raw(line_room.max(0.0))))
            .when(!runs_on, |line| line.flex_1())
            .min_w_0()
            .truncate()
            .text_size(px(11.5))
            .text_color(theme.text_faint)
            .child(SharedString::from(said.line.clone().unwrap_or_default()))
            .when_some(tip_of(line_cut.is_some()), |line, tip| line.tooltip(tip));
        let label = div()
            .flex_none()
            .w(px(label_w))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(tile)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    // The name has the whole of the column to itself: a chip beside it took half of it and the name was cut to a word and
                    // an ellipsis ("Claude..."), so the chip stands at the start of the line under it, before what the lane is at.
                    .child(probe::named(name, move || format!("timeline-name-{}", i + 1)))
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(design::XS))
                            .children(chip)
                            .child(probe::named(line, move || format!("timeline-line-{}", i + 1))),
                    ),
            )
            .into_any_element();
        (label, said)
    }

    /// One run as a pill: its look by the fill and the ink, what it did as up to two glyphs, its title, and, where its start is not
    /// known, an edge that fades into the card. Lane `i` of the model, run `place.run` of it.
    fn timeline_pill(&self, i: usize, lane: &Lane, place: &Placed, pane: Option<PaneId>, frame: &Frame, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let there = frame.story || pane.is_some();
        let run: &Run = &lane.runs[place.run];
        let asks = run.state == Pill::Needs && run.ended.is_none();
        let raised = design::fill(&theme, Tone::Raised);
        let (from, since_at) = frame
            .turns
            .get(i)
            .and_then(|lane_turns| lane_turns.get(place.run))
            .copied()
            .unwrap_or((run.state, frame.raw_now));
        let blend = turn_of(from, run.state, frame.raw_now.saturating_duration_since(since_at), frame.moves, &theme);
        let (fill, ink) = (blend.fill, blend.ink);
        // A pill of a pane that is not here is dim, and goes nowhere; a running pill's still dot and live edge stand in its ink (`theme.text`
        // when settled, whether motion is on or off).
        let ink = if there { ink } else { theme.text_faint };
        let tone = ink;
        let verbs = self.timeline_verbs(i, lane, place.run, run, frame.story);
        let width = place.x1 - place.x0;
        let body_w = if asks { (width - ANSWER_W - PILL_GAP).max(data::MIN_PILL_PT) } else { width };
        let shown = parts_of(body_w, place.text_fits, run.state == Pill::Running, verbs.len());
        let hover = design::hover_over(&theme, fill);
        let (lane_at, run_at) = (i, place.run);
        // look-allow: the pill's helper takes the one `GLYPH`, which is `ICON_SMALL`
        let glyph_of = |path: &'static str, size: f32, colour: Hsla| glyph(path, size, colour);
        let lead = match run.state {
            Pill::Done | Pill::Idle => Some((assets::CHECK, ink)),
            Pill::Failed => Some((assets::ALERT, if there { theme.danger } else { ink })),
            Pill::Needs => Some((assets::ALERT, ink)),
            Pill::Running => None,
        };
        let (title, lines) = self.timeline_hover(lane_at, lane, run_at, there, frame);
        let (title, lines) = (SharedString::from(title), lines.into_iter().map(SharedString::from).collect::<Vec<_>>());
        // The card's colour taken over the left end of the pill (`fades`): the ones that lie under the words come first.
        let masks = fades(place.x0, place.x1, place.open_left, place.fade_pt);
        let mask_of = |(from, width, a, b, _): (f32, f32, f32, f32, bool)| {
            let (a, b) = (Hsla { a, ..raised }, Hsla { a: b, ..raised });
            div()
                .absolute()
                .left(px(from))
                .top_0()
                .bottom_0()
                .w(px(width))
                .bg(gpui_kit::linear_gradient(90.0, gpui_kit::linear_color_stop(a, 0.0), gpui_kit::linear_color_stop(b, 1.0)))
        };
        let answer_btn = asks.then(|| {
            let label = board::Act::Answer.label();
            // A button is a fill and no line round it: the fill of the card on the pill that asks, or the chip's where the pane is gone.
            let (btn_bg, btn_ink) = if there { (raised, theme.warn) } else { (theme.chip, theme.text_faint) };
            let btn_hover = mix(raised, theme.waiting, 0.14);
            let group = SharedString::from(format!("timeline-answer-group-{}", i * 1000 + place.run));
            let drawn = div()
                .h(px(ANSWER_H))
                .px(px(6.0))
                .rounded(px(crate::design::R_SMALL))
                .bg(btn_bg)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(btn_ink)
                .when(there, |drawn| drawn.group_hover(group.clone(), move |style| style.bg(btn_hover)))
                .child(label);
            let mut btn = found_in_a_box(("timeline-answer", i * 1000 + place.run), ANSWER_H).group(group).child(drawn);
            if there {
                btn = btn
                    .cursor_pointer()
                    .tooltip(widgets::tip_with(label.to_string(), "Go to the question that waits".to_string(), theme));
                if let Some(pane_id) = pane {
                    btn = btn
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.timeline_answer(pane_id, window, cx);
                        }));
                }
            } else {
                btn = btn
                    .opacity(INERT_OPACITY)
                    .tooltip(widgets::tip_with(label.to_string(), NOT_IN_PANE_TIP.to_string(), theme));
            }
            let lane_no = lane_at + 1;
            probe::named(btn, move || format!("timeline-answer-{lane_no}-{run_at}")).into_any_element()
        });
        let mut pill = div()
            .id(("timeline-pill", i * 1000 + place.run))
            .tooltip(move |_, cx| {
                let (title, lines) = (title.clone(), lines.clone());
                cx.new(|_| HoverCard { title, lines, theme }).into()
            })
            .absolute()
            .left(px(place.x0))
            .top(px((LANE_H - PILL_H) / 2.0))
            .w(px(width))
            .h(px(PILL_H))
            .pl(px(PILL_PAD))
            .pr(px(if asks { 4.0 } else { PILL_PAD }))
            .flex()
            .items_center()
            .gap(px(PILL_GAP))
            .rounded(px(design::R_SMALL))
            .overflow_hidden()
            .bg(fill)
            .text_color(ink)
            .when(frame.keyed == Some((lane_at, run_at)), |pill| pill.shadow(design::focus_ring(&theme)))
            .when(there, |pill| {
                let pill = pill
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
                if let Some(pane_id) = pane {
                    pill.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        if asks {
                            this.timeline_answer(pane_id, window, cx);
                        } else {
                            this.timeline_open(pane_id, window, cx);
                        }
                    }))
                } else {
                    pill
                }
            })
            .children(masks.iter().filter(|mask| !mask.4).map(|&mask| mask_of(mask)))
            .children(verbs.iter().take(shown.verbs).map(|&verb| glyph_of(verb_icon(verb), GLYPH, ink)))
            .when(shown.dot, |pill| pill.child(div().size(px(DOT)).flex_none().rounded_full().bg(tone)))
            .when(shown.glyph, |pill| pill.children(lead.map(|(path, colour)| glyph_of(path, GLYPH, colour))))
            .when(shown.text, |pill| {
                pill.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .child(SharedString::from(run.title.clone())),
                )
            })
            .when(asks && !shown.text, |pill| pill.child(div().flex_1()))
            .children(answer_btn);
        // The live edge: where the run is now.
        if run.state == Pill::Running && run.ended.is_none() {
            pill = pill.child(div().absolute().right_0().top(px(EDGE_IN)).bottom(px(EDGE_IN)).w(px(EDGE_W)).rounded_full().bg(tone));
        }
        let arrived_at = frame
            .arrivals
            .get(i)
            .and_then(|la| la.get(place.run))
            .copied()
            .unwrap_or(frame.raw_now);
        let pill_alpha = pill_in(frame.raw_now.saturating_duration_since(arrived_at), frame.moves) * if there { 1.0 } else { INERT_OPACITY };
        pill = pill
            .when(pill_alpha < 1.0, |pill| pill.opacity(pill_alpha))
            .children(masks.iter().filter(|mask| mask.4).map(|&mask| mask_of(mask)));
        probe::named(pill, move || format!("timeline-pill-{}-{}", lane_at + 1, run_at + 1)).into_any_element()
    }

    /// What a run did, as up to two verbs: a run that is going on has the tally of the turn so far; one that ended has none kept (the
    /// feed holds no calls), and a picture's story has what its author gave it.
    fn timeline_verbs(&self, _lane_at: usize, lane: &Lane, _run_at: usize, run: &Run, story: bool) -> Vec<Verb> {
        #[cfg(feature = "offscreen")]
        if story {
            return story_verbs(_lane_at, _run_at);
        }
        let _ = story;
        if run.ended.is_some() {
            return Vec::new();
        }
        rail::doing_of(&lane.key).map(|(doing, _)| verbs_of(&doing.tally)).unwrap_or_default()
    }

    /// The last steps of the agent of a lane, the older first: what the card of its tab on the Board lists, or what a picture's story says.
    fn timeline_steps(&self, _lane_at: usize, lane: &Lane, _run_at: usize, story: bool) -> Vec<String> {
        #[cfg(feature = "offscreen")]
        if story {
            return story_steps(_lane_at, _run_at);
        }
        let _ = story;
        if lane.key.0 != self.machine {
            return Vec::new();
        }
        match self.tabs.iter().position(|tab| tab.root.contains(lane.key.1)) {
            Some(ix) => self.tab_steps(ix).into_iter().map(|(_, text)| text).collect(),
            None => Vec::new(),
        }
    }

    /// What the card of a pill says: its title and its lines (`hover_title`, `hover_lines`). A run that goes on says what the agent did last;
    /// one that ended says how long ago and what it said; a pane that is gone or outside Cursio says that it is not in a pane any more.
    fn timeline_hover(&self, lane_at: usize, lane: &Lane, run_at: usize, there: bool, frame: &Frame) -> (String, Vec<String>) {
        let run = &lane.runs[run_at];
        let between = |from: Instant, to: Instant| to.saturating_duration_since(from).as_secs();
        let end = run.ended.unwrap_or(frame.now);
        let ago = run.ended.map(|ended| between(ended, frame.now));
        let title = hover_title(&lane.name, run.state, run.began.map(|began| between(began, end)), ago);
        if !there {
            return (title, hover_lines(&[], Some(NOT_IN_PANE_TIP.to_string()), run.said.as_deref()));
        }
        // How a run ended is said as the cards and the rows say it: `stopped` for one that failed, `Done` for the rest.
        let foot = ago.and_then(|secs| match run.state {
            Pill::Done | Pill::Idle | Pill::Failed => steps::foot_words(Column::IdleDone, Some(look_of(run.state)), Some(secs)),
            Pill::Needs | Pill::Running => Some(format!("ended {}", crate::elapsed::ago(secs))),
        });
        let told = if run.ended.is_none() { self.timeline_steps(lane_at, lane, run_at, frame.story) } else { Vec::new() };
        (title, hover_lines(&told, foot, run.said.as_deref()))
    }

    /// Goes to the pane of a lane that asks: ends the overview and reveals the pane, as the Board's `Act::Answer` does, with the
    /// keyboard on the card that asks (`reveal_to_answer`), without answering the question.
    pub(super) fn timeline_answer(&mut self, pane_id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.end_overview(cx);
        self.reveal_to_answer(pane_id, window, cx);
    }

    /// Goes from the header's "N need you" count to the next pane that wants attention, in the window's own order
    /// (`next_attention`).
    pub(super) fn timeline_needs_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.end_overview(cx);
        self.next_attention(window, cx);
    }

    /// A pill is taken: the tab of its pane comes to the front with that pane in it, as the Open of a card of the Board does, and the
    /// overview is over. A pane that is not in this window is gone to by nothing.
    pub(super) fn timeline_open(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|tab| tab.root.contains(pane)) else {
            return;
        };
        self.tabs[ix].focused = pane;
        self.pick_card(ix, window, cx);
        // A pill that asks has its card in the pane: the keyboard is on it, as the Answer's is.
        self.hand_keyboard_to_card(pane, window, cx);
    }

    /// Return on the Timeline: a focused asking pill does what a press on `timeline_answer` does; any other pill is opened with
    /// `timeline_open`. False when the keys are on no pill; true when they are on one, also when it is of a pane that is not here.
    pub(super) fn timeline_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(overview) = self.overview.as_ref() else {
            return false;
        };
        let Some(at) = overview.timeline.at.get() else {
            return false;
        };
        match overview.timeline.pill_at(at) {
            Some((Some(pane), true)) => {
                self.timeline_answer(pane, window, cx);
                true
            }
            Some((Some(pane), false)) => {
                self.timeline_open(pane, window, cx);
                true
            }
            Some((None, _)) => true,
            None => false,
        }
    }

    /// What a script reads of the Timeline.
    pub(super) fn timeline_describe(&self, overview: &Overview, agents: &[rail::Agent], out: &mut String, cx: &gpui_kit::App) {
        let window = match overview.timeline.window.get() {
            0 => window_in(960.0),
            drawn => drawn,
        };
        let (model, story) = self.timeline_model(agents, window, cx);
        for line in model.describe() {
            out.push_str(&line);
            out.push('\n');
        }
        // What the label of each lane says: its name, the word of its chip (`-` for none), and the line under the name.
        for (i, lane) in model.lanes.iter().enumerate() {
            let agent = agents.iter().find(|agent| agent.key == lane.key);
            let pane = if story { None } else { self.timeline_pane(lane, agents, cx) };
            out.push_str(&format!(
                "timeline label {}: {} | {} | {}\n",
                i + 1,
                lane.name,
                lane_chip(lane.state).unwrap_or("-"),
                self.lane_second(lane, agent, pane, overview, agents, cx),
            ));
        }
        // What each label drew in the last frame: the name and the line as they were set (`-` where the label is a tile), and what the tooltip
        // of the lane holds when either was cut (`NAME / LINE`).
        for (i, said) in overview.timeline.said.borrow().iter().enumerate() {
            let tip = said.tip.as_ref().map_or_else(|| "-".to_string(), |(title, line)| format!("{title} / {line}"));
            out.push_str(&format!(
                "timeline shown {}: name {} | line {} | tip {tip}\n",
                i + 1,
                said.name.as_deref().unwrap_or("-"),
                said.line.as_deref().unwrap_or("-"),
            ));
        }
        // What the head says: the number that the bar says (`Head`), and the words as they are drawn, with what is at work before them.
        let lane_panes: Vec<Option<PaneId>> = model.lanes.iter().map(|lane| if story { None } else { self.timeline_pane(lane, agents, cx) }).collect();
        let bar = if story { Alerts::default() } else { self.board_alerts(agents, cx) };
        let head_says = Head::of(&model, story, &lane_panes, bar);
        out.push_str(&format!("timeline needs: {}\n", head_says.asking));
        out.push_str(&format!("timeline head: {}\n", head_says.words()));
        out.push_str(&format!("timeline window: {window} m\n"));
        match overview.timeline.at.get() {
            Some((lane, pill)) => out.push_str(&format!("timeline keys: lane {} pill {}\n", lane + 1, pill + 1)),
            None => out.push_str("timeline keys: none\n"),
        }
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "timeline_cuts_tests.rs"]
mod cuts_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "timeline_question_tests.rs"]
mod question_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_is_as_wide_as_the_window_leaves_and_no_wider_than_960_points() {
        assert_eq!(card_width(1400.0), CARD_MOST);
        assert_eq!(card_width(960.0), 912.0);
        assert_eq!(card_width(520.0), 472.0);
        assert_eq!(card_width(100.0), CARD_LEAST, "a window too narrow for it still gets a card of the least");
        assert!(card_width(520.0) < WIDE_FROM && card_width(960.0) >= WIDE_FROM);
    }

    #[test]
    fn how_far_back_the_timeline_looks_and_the_names_of_its_lanes_are_plain_text_with_no_fill_no_corners_and_no_hand() {
        let theme = Theme::new(Appearance::Dark);
        let (mut window, mut name) = (window_words(40, theme), lane_name("builder".to_string(), true, theme));
        for (what, style) in [("the window", window.style()), ("a lane name", name.style())] {
            assert!(style.background.is_none(), "{what} has no fill, which is what makes a button");
            assert!(style.mouse_cursor.is_none(), "{what} has no hand");
            assert!(style.corner_radii.top_left.is_none() && style.corner_radii.bottom_right.is_none(), "{what} has no round corners");
        }
    }

    #[test]
    fn the_count_of_the_header_says_needs_for_one_pane_and_need_for_more() {
        assert_eq!(asking_words(1), "1 needs you");
        assert_eq!(asking_words(2), "2 need you");
        assert_eq!(asking_words(12), "12 need you");
    }

    #[test]
    fn the_axis_says_every_five_minutes_and_every_ten_where_five_are_under_44_points() {
        assert_eq!(tick_step(18.0), 5, "90 points apart");
        assert_eq!(tick_step(8.8), 5, "44 points apart is room enough");
        assert_eq!(tick_step(8.7), 10);
        assert_eq!(ticks(20, 5), [5, 10, 15, 20]);
        assert_eq!(ticks(40, 10), [10, 20, 30, 40]);
        assert_eq!(ticks(12, 5), [5, 10], "a minute that is not a whole step is not said");
        assert!(ticks(3, 5).is_empty());
    }

    #[test]
    fn a_run_has_the_look_that_its_state_has_in_every_list_of_agents() {
        for (pill, word) in [
            (Pill::Running, "Working"),
            (Pill::Needs, "Needs you"),
            (Pill::Done, "Done"),
            (Pill::Failed, "Failed"),
            (Pill::Idle, "Idle"),
        ] {
            assert_eq!(look_of(pill).word(), word);
            assert_eq!(Pill::from_agent_state(look_of(pill).state()), pill, "and back");
        }
    }

    #[test]
    fn a_lane_that_is_idle_done_asks_or_failed_says_so_and_one_at_work_does_not() {
        assert_eq!(lane_chip(Pill::Idle), Some("Idle"));
        assert_eq!(lane_chip(Pill::Needs), Some("Needs you"));
        // S3-6: an agent that ended its turn well is `Done` here as in the Sessions list and on the Board's card, not `Idle` (that is the
        // word of an agent that has said nothing); only a lane at work has no chip.
        assert_eq!(lane_chip(Pill::Done), Some("Done"));
        assert_eq!(lane_chip(Pill::Running), None);
    }

    #[test]
    fn a_lane_chip_is_the_word_that_every_list_of_agents_says_for_the_state() {
        // The chip takes its word from the one table (`Look::word`), so a state cannot have a second name in the Timeline: the finding
        // was a finished agent that was `Idle` here, `Done` in the Sessions list and `finished` on the Board.
        for pill in [Pill::Idle, Pill::Done, Pill::Needs, Pill::Failed] {
            assert_eq!(lane_chip(pill), Some(look_of(pill).word()), "{pill:?}");
        }
        assert_ne!(lane_chip(Pill::Done), lane_chip(Pill::Idle), "ended well and said nothing are two states");
    }

    #[test]
    fn a_lane_that_failed_says_the_word_that_the_card_of_the_board_and_the_grid_say() {
        assert_eq!(lane_chip(Pill::Failed), Some("Failed"));
        assert_eq!(lane_chip(Pill::Failed), Some(rail::Look::Error.word()), "one word, from the one place that says how an agent stands");
        let theme = Theme::new(Appearance::Dark);
        let (fill, ink) = pill_colours(Pill::Failed, &theme);
        assert_eq!(ink, theme.danger, "in the danger tone, as the pill of a run that failed");
        assert_ne!(fill, theme.chip, "and not in the grey of a lane at rest");
    }

    #[test]
    fn a_lane_does_not_say_under_its_name_the_word_that_its_chip_has_just_said() {
        let said = |line: &str, chip| under_its_chip(line.to_string(), chip);
        assert_eq!(said("Failed: lint: 14 errors", lane_chip(Pill::Failed)), "lint: 14 errors");
        assert_eq!(said("Needs you: Drop the legacy table?", lane_chip(Pill::Needs)), "Drop the legacy table?");
        // Another word than the chip's, no chip, or nothing after the word: as the card of the Board says it.
        assert_eq!(said("Failed: lint: 14 errors", lane_chip(Pill::Needs)), "Failed: lint: 14 errors");
        assert_eq!(said("Refactoring the parser", lane_chip(Pill::Running)), "Refactoring the parser");
        assert_eq!(said("Updated the docs", lane_chip(Pill::Idle)), "Updated the docs");        assert_eq!(said("Failed: ", lane_chip(Pill::Failed)), "Failed: ");
        assert_eq!(said("Failed", lane_chip(Pill::Failed)), "Failed");
        assert_eq!(said("Failed to start: no key", lane_chip(Pill::Failed)), "Failed to start: no key", "only the word and its colon");
    }

    #[test]
    fn the_two_things_done_most_are_the_glyphs_of_a_run_and_thinking_is_not_one() {
        // `Tally` has a field of its own that is private, so it is built by assigning.
        let mut tally = crate::activity::Tally::default();
        (tally.read, tally.edited, tally.ran, tally.thoughts, tally.searched) = (5, 2, 2, 40, 1);
        assert_eq!(verbs_of(&tally), [Verb::Read, Verb::Edit], "five reads, then of two alike the edits before the runs");
        let mut one = crate::activity::Tally::default();
        one.fetched = 1;
        assert_eq!(verbs_of(&one), [Verb::Fetch]);
        let mut thinking = crate::activity::Tally::default();
        thinking.thoughts = 9;
        assert!(verbs_of(&thinking).is_empty());
        let icons: std::collections::HashSet<&str> =
            [Verb::Read, Verb::Search, Verb::Fetch, Verb::Run, Verb::Edit, Verb::Agent, Verb::Other, Verb::Think].into_iter().map(verb_icon).collect();
        assert_eq!(icons.len(), 8, "each call has a glyph of its own");
    }

    #[test]
    fn a_pill_draws_what_it_has_room_for_and_always_what_it_is() {
        // 28 points is one glyph: the dot of a run that is going on; a run that ended says how, by a glyph, where there is no verb.
        assert_eq!(parts_of(28.0, false, true, 2), Parts { verbs: 0, dot: true, glyph: false, text: false });
        assert_eq!(parts_of(28.0, false, false, 0), Parts { verbs: 0, dot: false, glyph: true, text: false });
        // Room for the verbs, the dot and the words.
        assert_eq!(parts_of(200.0, true, true, 2), Parts { verbs: 2, dot: true, glyph: false, text: true });
        // A verb takes the place of the glyph of how it ended.
        assert_eq!(parts_of(120.0, true, false, 1), Parts { verbs: 1, dot: false, glyph: false, text: true });
        // Words are drawn only where at least TEXT_ROOM points are left of them.
        assert!(!parts_of(60.0, true, true, 2).text, "both verbs and the dot take what the words would have");
        assert_eq!(parts_of(50.0, true, true, 2).verbs, 1, "one verb of the two is what fits beside the dot");
        assert!(parts_of(48.0, true, false, 0).text, "a glyph and 14 points of words in 48, the least that the data draws words in");
        assert!(!parts_of(47.0, true, false, 0).text);
        // The title is never drawn where the data says it does not fit.
        assert!(!parts_of(300.0, false, true, 0).text);
    }

    #[test]
    fn the_left_end_of_a_pill_fades_into_the_card_where_the_track_begins_and_where_the_start_is_not_known() {
        // From the track's own edge: whole there and gone 37 points in.
        assert_eq!(fades(0.0, 100.0, false, 37.0), [(0.0, 37.0, 1.0, 0.0, true)], "over the words: the run goes on out of sight");
        // A pill that begins 20 points in has what is left of the fade: 17 points of it, from 46 % to nothing.
        let part = fades(20.0, 100.0, false, 37.0);
        assert_eq!(part.len(), 1);
        assert!((part[0].2 - (1.0 - 20.0 / 37.0)).abs() < 1e-6 && part[0].3 == 0.0 && part[0].1 == 17.0);
        // One that ends inside the zone fades only as far as it goes.
        let short = fades(5.0, 33.0, false, 37.0);
        assert_eq!(short[0].1, 28.0);
        assert!((short[0].3 - (1.0 - 33.0 / 37.0)).abs() < 1e-6);
        // Past the zone, a run of a known start has none; one of an unknown start has its own 24 points of fade, under its words, or two
        // fifths of a pill that is narrower than 60 points.
        assert!(fades(200.0, 300.0, false, 37.0).is_empty());
        assert_eq!(fades(200.0, 300.0, true, 37.0), [(0.0, OPEN_FADE, 1.0, 0.0, false)]);
        assert_eq!(fades(200.0, 230.0, true, 37.0), [(0.0, 12.0, 1.0, 0.0, false)]);
    }

    #[test]
    fn a_hand_off_leaves_the_end_of_a_run_drops_to_the_other_lane_and_goes_into_the_start_of_the_next() {
        let path = link_path((100.0, 24.0), (110.0, 72.0));
        assert_eq!(path, [(100.0, 24.0), (105.0, 24.0), (105.0, 72.0), (110.0, 72.0)]);
        // The next one began before this one ended: the drop is right of the end, and no stub goes back into it.
        let back = link_path((100.0, 24.0), (90.0, 72.0));
        assert_eq!(back, [(100.0, 24.0), (104.0, 24.0), (104.0, 72.0)]);
        // Straight down where both are at the same place.
        assert_eq!(link_path((50.0, 24.0), (50.0, 72.0)).len(), 3);
    }

    #[test]
    fn a_dashed_line_is_a_point_thick_with_dashes_and_gaps_of_three() {
        let across = dashes(&[(0.0, 10.0), (12.0, 10.0)]);
        assert_eq!(across, [(0.0, 9.5, 3.0, 1.0), (6.0, 9.5, 3.0, 1.0)]);
        let down = dashes(&[(5.0, 0.0), (5.0, 8.0)]);
        assert_eq!(down, [(4.5, 0.0, 1.0, 3.0), (4.5, 6.0, 1.0, 2.0)], "the last dash is cut where the line ends");
        let elbow = dashes(&link_path((0.0, 0.0), (10.0, 12.0)));
        assert!(elbow.iter().all(|&(_, _, w, h)| (w == 1.0) != (h == 1.0) || w == h), "each dash is horizontal or vertical");
        assert!(dashes(&[(1.0, 1.0)]).is_empty() && dashes(&[]).is_empty());
    }

    #[test]
    fn the_veil_of_what_was_not_kept_ends_where_the_oldest_line_is() {
        let now = Instant::now();
        let at = |mins: u64| now.checked_sub(std::time::Duration::from_secs(mins * 60));
        let line = |kept: Option<Instant>| Timeline {
            lanes: Vec::new(),
            links: Vec::new(),
            now,
            window: 30,
            memory_from: kept,
            counts: Default::default(),
        };
        assert_eq!(veil_edge(&line(None), 18.0), None, "nothing was cut");
        let edge = veil_edge(&line(at(24)), 18.0).unwrap();
        assert!((edge - 6.0 * 18.0).abs() < 0.1, "24 minutes ago in a window of 30 is 6 minutes in: {edge}");
        assert_eq!(veil_edge(&line(at(45)), 18.0), None, "older than the track is no veil");
    }

    #[test]
    fn a_seat_word_is_a_product_and_what_an_agent_calls_itself_is_left_as_it_is() {
        assert_eq!(product_words("claude"), "Claude Code");
        assert_eq!(product_words("opencode"), "OpenCode");
        assert_eq!(product_words("Claude Code"), "Claude Code");
        assert_eq!(product_words("omp"), "Omp");
        assert_eq!(product_words(""), "");
    }

    #[test]
    fn the_card_of_a_pill_has_a_title_of_three_parts_and_two_lines_of_what_the_run_did() {
        assert_eq!(hover_title("Writer", Pill::Running, Some(16 * 60), None), "Writer \u{b7} Working \u{b7} 16m");
        assert_eq!(hover_title("Writer", Pill::Needs, Some(20), Some(5)), "Writer \u{b7} Needs you \u{b7} 20s", "a length is said before an age");
        assert_eq!(hover_title("Ops", Pill::Failed, None, Some(7 * 60)), "Ops \u{b7} Failed \u{b7} 7m ago");
        assert_eq!(hover_title("Ops", Pill::Failed, None, None), "Ops \u{b7} Failed");
        // An agent that has told its steps: the last two, the older first.
        let told = ["Read the file", "Edited it", "Ran the tests"].map(String::from);
        assert_eq!(hover_lines(&told, Some("Done 4m ago".into()), Some("Done")), ["\u{2022} Edited it", "\u{2022} Ran the tests"]);
        assert_eq!(hover_lines(&told[..1], None, None), ["\u{2022} Read the file"]);
        // One that has not: how long ago it ended, and what it said, cut to a line.
        let said = "Smoke gate exited\nwith code 1";
        assert_eq!(hover_lines(&[], Some("stopped 7m ago".into()), Some(said)), ["\u{2022} stopped 7m ago", "\u{2022} Smoke gate exited with code 1"]);
        assert_eq!(hover_lines(&[], None, Some("  ")), Vec::<String>::new(), "a blank is no line");
        let long = "word ".repeat(40);
        let cut = hover_lines(&[], None, Some(&long));
        assert!(cut[0].chars().count() <= HOVER_LINE && cut[0].ends_with('\u{2026}'), "{cut:?}");
    }

    #[test]
    fn a_newline_is_a_space_in_a_tooltip_so_the_card_of_a_pill_has_its_own_second_line() {
        // `widgets::Tip` says its hint through `tip_words`: two lines cannot be given to it, which is why `HoverCard` is a view of its own.
        assert_eq!(widgets::tip_words("one\ntwo", 40), "one two");
    }

    #[test]
    fn the_drawn_clock_steps_by_fifteen_seconds_when_motion_is_off_and_is_exact_when_motion_is_on() {
        let base = drawn_now(widgets::now(), false);
        let at_14 = base + Duration::from_secs(14);
        let at_16 = base + Duration::from_secs(16);
        let began = base - Duration::from_secs(10 * 60);
        let ended = base - Duration::from_secs(4 * 60);

        let place_at = |raw_now: Instant, moves: bool| -> (f32, f32) {
            let now = drawn_now(raw_now, moves);
            let line = Timeline {
                lanes: vec![Lane {
                    key: (None, 1),
                    name: "Writer".into(),
                    mark: "codex".into(),
                    seat: None,
                    place: None,
                    model: None,
                    state: Pill::Done,
                    runs: vec![Run {
                        began: Some(began),
                        ended: Some(ended),
                        state: Pill::Done,
                        title: "Draft migration".into(),
                        said: None,
                        whole: true,
                        state_since: Some(ended),
                    }],
                }],
                links: Vec::new(),
                now,
                window: 30,
                memory_from: None,
                counts: Default::default(),
            };
            let placed = line.layout(30.0 * data::PX_PER_MIN, data::PX_PER_MIN);
            (placed[0].x0, placed[0].x1)
        };

        // With `moves` false, two instants 14 s apart give the same x; 16 s apart step by 4.5 pt (15 s at 18 pt/min).
        assert_eq!(drawn_now(base, false), drawn_now(at_14, false));
        assert_eq!(place_at(base, false), place_at(at_14, false));
        assert_ne!(drawn_now(base, false), drawn_now(at_16, false));
        let (x0_base, x1_base) = place_at(base, false);
        let (x0_16, x1_16) = place_at(at_16, false);
        assert_ne!((x0_base, x1_base), (x0_16, x1_16));
        assert!(((x0_base - x0_16) - 4.5).abs() < 1e-4, "steps by 4.5 pt every 15 s: {x0_base} -> {x0_16}");
        assert!(((x1_base - x1_16) - 4.5).abs() < 1e-4, "steps by 4.5 pt every 15 s: {x1_base} -> {x1_16}");

        // With `moves` true, they always differ.
        assert_ne!(drawn_now(base, true), drawn_now(at_14, true));
        assert_ne!(drawn_now(at_14, true), drawn_now(at_16, true));
        assert_ne!(place_at(base, true), place_at(at_14, true));
        assert_ne!(place_at(at_14, true), place_at(at_16, true));
        assert_ne!(place_at(base, true), place_at(at_16, true));
    }

    #[test]
    fn a_pill_turns_between_states_on_its_tempo_and_at_once_when_failed_or_still() {
        let theme = Theme::new(Appearance::Dark);
        let (needs_fill, needs_ink) = pill_colours(Pill::Needs, &theme);
        let (run_fill, run_ink) = pill_colours(Pill::Running, &theme);
        let (done_fill, done_ink) = pill_colours(Pill::Done, &theme);
        let (fail_fill, fail_ink) = pill_colours(Pill::Failed, &theme);

        // Amber to working: 300 ms (`Dur::SLOWER`) with `Curve::EASE_IN_OUT`.
        let at_0 = turn_of(Pill::Needs, Pill::Running, Duration::ZERO, true, &theme);
        assert_eq!(at_0, Blend { mix: 0.0, fill: needs_fill, ink: needs_ink });
        let at_half = turn_of(Pill::Needs, Pill::Running, Duration::from_millis(150), true, &theme);
        assert!((at_half.mix - 0.5).abs() < 0.01, "halfway at 150 ms: {}", at_half.mix);
        assert_ne!(at_half.fill, needs_fill);
        assert_ne!(at_half.fill, run_fill);
        assert_ne!(at_half.ink, needs_ink);
        assert_ne!(at_half.ink, run_ink);
        let at_end = turn_of(Pill::Needs, Pill::Running, widgets::Dur::SLOWER, true, &theme);
        assert_eq!(at_end, Blend { mix: 1.0, fill: run_fill, ink: run_ink });

        // Working to done: 200 ms (`Dur::SLOW`) with `Curve::EASE_IN_OUT`.
        let done_0 = turn_of(Pill::Running, Pill::Done, Duration::ZERO, true, &theme);
        assert_eq!(done_0, Blend { mix: 0.0, fill: run_fill, ink: run_ink });
        let done_half = turn_of(Pill::Running, Pill::Done, Duration::from_millis(100), true, &theme);
        assert!((done_half.mix - 0.5).abs() < 0.01, "halfway at 100 ms: {}", done_half.mix);
        assert_ne!(done_half.fill, run_fill);
        assert_ne!(done_half.fill, done_fill);
        let done_end = turn_of(Pill::Running, Pill::Done, widgets::Dur::SLOW, true, &theme);
        assert_eq!(done_end, Blend { mix: 1.0, fill: done_fill, ink: done_ink });

        // Anything to failed is at once, even at 0 ms with `moves` true.
        for from in [Pill::Running, Pill::Needs, Pill::Done, Pill::Idle] {
            assert_eq!(
                turn_of(from, Pill::Failed, Duration::ZERO, true, &theme),
                Blend { mix: 1.0, fill: fail_fill, ink: fail_ink },
            );
        }

        // With `moves` false, every transition gives the end state at 0 ms.
        assert_eq!(
            turn_of(Pill::Needs, Pill::Running, Duration::ZERO, false, &theme),
            Blend { mix: 1.0, fill: run_fill, ink: run_ink },
        );
        assert_eq!(
            turn_of(Pill::Running, Pill::Done, Duration::ZERO, false, &theme),
            Blend { mix: 1.0, fill: done_fill, ink: done_ink },
        );
    }

    #[test]
    fn a_lane_chip_and_a_new_pill_with_its_link_fade_on_their_tempos_and_at_once_when_still() {
        // Lane chip coming in: `Tempo::LEAVE` (200 ms `Curve::OUT_STRONG`, the Board's `settle`).
        assert_eq!(chip_in(Duration::ZERO, true), 0.0);
        let chip_in_half = chip_in(Duration::from_millis(100), true);
        assert!(chip_in_half > 0.5 && chip_in_half < 1.0, "out-strong is past half at 100 ms: {chip_in_half}");
        assert_eq!(chip_in(widgets::Tempo::LEAVE.time, true), 1.0);
        assert_eq!(chip_in(Duration::ZERO, false), 1.0, "moves false gives the end at 0 ms");

        // Lane chip going out: `Dur::FAST` (100 ms).
        assert_eq!(chip_out(Duration::ZERO, true), 1.0);
        let chip_out_half = chip_out(Duration::from_millis(50), true);
        assert!(chip_out_half > 0.0 && chip_out_half < 0.5, "fading out at 50 ms: {chip_out_half}");
        assert_eq!(chip_out(widgets::Dur::FAST, true), 0.0);
        assert_eq!(chip_out(Duration::ZERO, false), 0.0, "moves false gives the end at 0 ms");

        // A new pill and its link fading in together: `Tempo::ARRIVE` (150 ms `Curve::OUT_QUINT`).
        assert_eq!(pill_in(Duration::ZERO, true), 0.0);
        let pill_half = pill_in(Duration::from_millis(75), true);
        assert!(pill_half > 0.5 && pill_half < 1.0, "out-quint is past half at 75 ms: {pill_half}");
        assert_eq!(pill_in(widgets::Tempo::ARRIVE.time, true), 1.0);
        assert_eq!(pill_in(Duration::ZERO, false), 1.0, "moves false gives the end at 0 ms");
    }

    #[test]
    fn where_motion_is_not_wanted_the_timeline_is_whole_at_once_and_asks_for_no_frame() {
        let now = widgets::now();
        let settled = now.checked_sub(Duration::from_secs(10)).unwrap_or(now);
        let lanes = vec![Lane {
            key: (None, 1),
            name: "Researcher".into(),
            mark: "claude".into(),
            seat: None,
            place: None,
            model: None,
            state: Pill::Running,
            runs: vec![Run {
                began: Some(now),
                ended: None,
                state: Pill::Running,
                title: "Trace session restore".into(),
                said: None,
                whole: false,
                state_since: Some(now),
            }],
        }];

        // With `moves` false, even at `0 ms` after a turn, a chip change, and a pill arrival, no animation frame is asked for.
        let still_frame = Frame {
            now,
            raw_now: now,
            moves: false,
            story: false,
            keyed: None,
            turns: vec![vec![(Pill::Needs, now)]],
            chips: vec![(Some(Pill::Needs), true, now)],
            arrivals: vec![vec![now]],
        };
        assert!(!still_frame.moving(&lanes));

        // With `moves` true, while a turn, a chip, or an arrival is under its duration, `moving` is true.
        let turn_in_flight = Frame {
            moves: true,
            chips: vec![(None, false, settled)],
            arrivals: vec![vec![settled]],
            ..still_frame
        };
        assert!(turn_in_flight.moving(&lanes));

        let chip_in_flight = Frame {
            moves: true,
            turns: vec![vec![(Pill::Running, settled)]],
            chips: vec![(Some(Pill::Needs), false, now)],
            arrivals: vec![vec![settled]],
            ..still_frame
        };
        assert!(chip_in_flight.moving(&lanes));

        let arrival_in_flight = Frame {
            moves: true,
            turns: vec![vec![(Pill::Running, settled)]],
            chips: vec![(None, false, settled)],
            arrivals: vec![vec![now]],
            ..still_frame
        };
        assert!(arrival_in_flight.moving(&lanes));

        // Once every transition has reached its duration, `moving` is false again (zero frames until the next 500 ms repaint).
        let at_rest = Frame {
            raw_now: now + widgets::Dur::SLOWER,
            moves: true,
            turns: vec![vec![(Pill::Needs, now)]],
            chips: vec![(Some(Pill::Needs), false, now)],
            arrivals: vec![vec![now]],
            ..still_frame
        };
        assert!(!at_rest.moving(&lanes));
    }

    #[test]
    fn a_running_pills_dot_stands_still_and_asks_for_no_animation_frame_whether_motion_is_on_or_off() {
        let now = widgets::now();
        let began = now.checked_sub(Duration::from_secs(11 * 60)).unwrap_or(now);
        let lanes = vec![Lane {
            key: (None, 1),
            name: "Researcher".into(),
            mark: "claude".into(),
            seat: None,
            place: None,
            model: None,
            state: Pill::Running,
            runs: vec![Run {
                began: Some(began),
                ended: None,
                state: Pill::Running,
                title: "Trace session restore edge cases".into(),
                said: None,
                whole: true,
                state_since: Some(began),
            }],
        }];

        // The running pill shows its dot (`parts_of` has `dot: true`).
        assert!(parts_of(180.0, true, true, 2).dot);

        // Whether `moves` is true or false, and across subsequent ticks of a running pill, `State` and `Frame::moving` ask for no frame.
        let state = State::default();
        for offset_ms in [0_u64, 50, 120, 250, 500, 2_000] {
            let at = now + Duration::from_millis(offset_ms);
            let turns = state.record_turns(&lanes, at);
            let chips = state.record_chips(&lanes, at);
            let arrivals = state.record_arrivals(&lanes, &turns, at);
            for moves in [false, true] {
                let frame = Frame {
                    now: drawn_now(at, moves),
                    raw_now: at,
                    moves,
                    story: false,
                    keyed: None,
                    turns: turns.clone(),
                    chips: chips.clone(),
                    arrivals: arrivals.clone(),
                };
                assert!(
                    !frame.moving(&lanes),
                    "running pill's still dot must never ask for an animation frame (moves={moves}, offset={offset_ms}ms)",
                );
            }
        }
    }

    #[cfg(feature = "offscreen")]
    struct QueueSpy {
        queue: crate::waiting::Queue,
        answers: usize,
    }

    #[cfg(feature = "offscreen")]
    impl QueueSpy {
        fn new() -> Self {
            Self { queue: crate::waiting::Queue::default(), answers: 0 }
        }

        fn sync(&mut self, ws: &Workspace, now: Instant, cx: &gpui_kit::App) -> usize {
            self.queue.sync(ws.waiting_items(cx), now);
            self.queue.count()
        }

        fn answer(
            &mut self,
            id: &crate::waiting::Id,
            by: crate::waiting::Place,
            pick: crate::waiting::Pick,
            now: Instant,
        ) -> Result<crate::waiting::Taken, crate::waiting::Refused> {
            self.answers += 1;
            self.queue.answer(id, by, pick, now)
        }
    }

    #[cfg(feature = "offscreen")]
    fn pane_info(id: u32, process: &str, status: Option<crate::wire::PaneStatus>) -> PaneInfo {
        PaneInfo {
            id,
            pid: id + 100,
            cols: 80,
            rows: 24,
            scrollback: 100,
            process: process.to_string(),
            cwd: Some("/tmp/project".to_string()),
            title: None,
            exited: None,
            status,
            name: None,
            ports: Vec::new(),
            parent: None,
            children: Vec::new(),
            manager: false,
            tab: None,
        }
    }

    #[cfg(feature = "offscreen")]
    fn status_of(state: AgentState, agent: &str, message: &str, task: &str, serial: u64) -> crate::wire::PaneStatus {
        crate::wire::PaneStatus {
            state,
            message: Some(message.to_string()),
            serial,
            task: Some(task.to_string()),
            activity: None,
            agent: Some(agent.to_string()),
            subagents: Vec::new(),
            session: Some(format!("sess-{serial}")),
            doing: None,
        }
    }

    #[cfg(feature = "offscreen")]
    fn quiet_workspace(window: &mut Window, cx: &mut Context<Workspace>) -> Workspace {
        let session = Session::connect(false).expect("test session");
        session.close();
        let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
        let scheme = crate::theme::schemes::default_for(Appearance::Dark);
        let mut ws = Workspace::new(scheme, Config::default(), session, crate::config::State::default(), None, machines, window, cx);
        ws._scan = None;
        ws._quiet = None;
        ws._news = None;
        ws.files.watch = None;
        ws.projects.watch = None;
        ws.browser = super::super::browser_view::Browser::new(cx);
        ws.runs = super::super::schedules::Runs::default();
        let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
        for id in ids {
            ws.session.unregister(id);
        }
        ws.tabs.clear();
        ws.panes.clear();
        ws
    }

    #[cfg(feature = "offscreen")]
    fn attach_test_tab(ws: &mut Workspace, info: &PaneInfo, tab_name: &str, attention: bool, window: &mut Window, cx: &mut Context<Workspace>) -> PaneId {
        let id = ws.attach_pane(info, window, cx);
        ws.session.unregister(id);
        if let Some(pane) = ws.panes.get_mut(&id) {
            pane.attention = attention;
        }
        let tab_id = ws.next_tab;
        ws.next_tab += 1;
        ws.tabs.push(Tab {
            id: tab_id,
            root: Node::Leaf(id),
            focused: id,
            name: Some(tab_name.to_string()),
            kept_with: None,
            pinned: false,
            zoomed: None,
        });
        id
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn a_press_answers_nothing_and_leaves_the_question_and_every_other_pane_as_they_were(cx: &mut gpui_kit::TestAppContext) {
        use crate::workspace::popover_kit;

        let (_guard, _handle, workspace) = popover_kit::window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            // Pane 1 (Tab 0): another pane that has its own attention flag set.
            let done_info = pane_info(1, "claude", Some(status_of(AgentState::Done, "Researcher", "Done", "Audit routes", 1)));
            attach_test_tab(&mut ws, &done_info, "Researcher", true, window, cx);

            // Pane 2 (Tab 1): a thread pane with an open ACP ask (`Event::Ask`) and `AgentState::Waiting`.
            let chat_info = pane_info(2, "cursio", Some(status_of(AgentState::Waiting, "Writer", "Permission: Write src/lib.rs?", "Draft migration", 1)));
            let chat_pane = attach_test_tab(&mut ws, &chat_info, "Writer", true, window, cx);
            let terminal = ws.panes[&chat_pane].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        crate::chat::Event::Reset,
                        crate::chat::Event::Hello { who: "Writer".into(), cwd: "/tmp/project".into(), ready: true, session: Some("s-writer".into()) },
                        crate::chat::Event::User { text: "Draft migration".into(), queued: false, files: Vec::new() },
                        crate::chat::Event::Started,
                        crate::chat::Event::Ask {
                            id: 7,
                            what: crate::chat::AskKind::Permission,
                            title: "Write src/lib.rs?".into(),
                            details: Vec::new(),
                            offers: vec!["Allow".into(), "Reject".into()],
                            shape: crate::chat::Shape::default(),
                        },
                    ],
                    cx,
                );
            });

            // Pane 3 (Tab 2): a terminal pane with a question (`AgentState::Waiting`).
            let term_info = pane_info(3, "codex", Some(status_of(AgentState::Waiting, "Reviewer", "Question: Run migration?", "Check schema", 1)));
            attach_test_tab(&mut ws, &term_info, "Reviewer", true, window, cx);

            ws.active = 0;
            ws
        });

        let now = widgets::now();
        let mut spy = QueueSpy::new();

        // Both the thread ask (pane 2) and the terminal ask (pane 3) are in `waiting::Queue`, and both panes stand in `Look::Waiting`.
        workspace.update(cx, |ws, cx| {
            assert_eq!(spy.sync(ws, now, cx), 2);
            assert_eq!(spy.answers, 0);
            let agents = ws.agents(cx);
            assert_eq!(agents.iter().find(|a| a.key.1 == 2).map(|a| a.look), Some(rail::Look::Waiting));
            assert_eq!(agents.iter().find(|a| a.key.1 == 3).map(|a| a.look), Some(rail::Look::Waiting));
            assert!(ws.panes[&1].attention && ws.panes[&2].attention && ws.panes[&3].attention);
        });

        // (a), (b), (c) for the thread pane (pane 2, lane 1): a press on `timeline-answer-1-0`, and a second press on `timeline-needs-1`,
        // end the overview and reveal pane 2, leave `waiting::Queue`'s length and `Look::Waiting` unchanged, never call `Queue::answer`,
        // and leave pane 1 and pane 3's attention untouched.
        for (press, control) in [(1, "timeline-answer-1-0"), (2, "timeline-needs-1")] {
            let _ = _handle.update(cx, |_, window, cx| {
                workspace.update(cx, |ws, cx| {
                    ws.open_overview_in(ViewMode::Timeline, window, cx);
                    assert_eq!(ws.open_view(), Some(ViewMode::Timeline));
                });
            });
            let drawn = popover_kit::drawn(cx, _handle, "timeline-");
            for expected in ["timeline-needs", "timeline-needs-1", "timeline-answer-1-0", "timeline-needs-2", "timeline-answer-2-0"] {
                assert!(drawn.iter().any(|name| name == expected), "missing {expected} in {drawn:?}");
            }
            popover_kit::click(cx, _handle, "timeline-", control);
            workspace.update(cx, |ws, cx| {
                assert_eq!(ws.open_view(), None, "press {press} ({control}) closes the overview");
                assert_eq!((ws.active, ws.tabs[1].focused), (1, 2), "press {press} ({control}) reveals the thread pane");
                assert_eq!(spy.sync(ws, now, cx), 2, "press {press} ({control}) leaves waiting::Queue length unchanged");
                assert_eq!(spy.answers, 0, "press {press} ({control}) never calls Queue::answer");
                let asked = ws.panes[&2].terminal.read(cx).chat().and_then(|chat| chat.asked()).map(|ask| ask.id);
                assert_eq!(asked, Some(7), "press {press} ({control}) leaves the thread's ACP ask open");
                let agents = ws.agents(cx);
                assert_eq!(agents.iter().find(|a| a.key.1 == 2).map(|a| a.look), Some(rail::Look::Waiting));
                assert_eq!(agents.iter().find(|a| a.key.1 == 3).map(|a| a.look), Some(rail::Look::Waiting));
                assert!(ws.panes[&1].attention, "press {press} ({control}) changes no other pane's attention (pane 1)");
                assert!(ws.panes[&3].attention, "press {press} ({control}) changes no other pane's attention (pane 3)");
            });
        }

        // (a), (b), (c) for the terminal pane (pane 3, lane 2): a press on `timeline-answer-2-0`, and a second press on `timeline-needs-2`,
        // behave identically.
        for (press, control) in [(1, "timeline-answer-2-0"), (2, "timeline-needs-2")] {
            let _ = _handle.update(cx, |_, window, cx| {
                workspace.update(cx, |ws, cx| {
                    ws.open_overview_in(ViewMode::Timeline, window, cx);
                    assert_eq!(ws.open_view(), Some(ViewMode::Timeline));
                });
            });
            popover_kit::click(cx, _handle, "timeline-", control);
            workspace.update(cx, |ws, cx| {
                assert_eq!(ws.open_view(), None, "terminal press {press} ({control}) closes the overview");
                assert_eq!((ws.active, ws.tabs[2].focused), (2, 3), "terminal press {press} ({control}) reveals the terminal pane");
                assert_eq!(spy.sync(ws, now, cx), 2, "terminal press {press} ({control}) leaves waiting::Queue length unchanged");
                assert_eq!(spy.answers, 0, "terminal press {press} ({control}) never calls Queue::answer");
                let agents = ws.agents(cx);
                assert_eq!(agents.iter().find(|a| a.key.1 == 2).map(|a| a.look), Some(rail::Look::Waiting));
                assert_eq!(agents.iter().find(|a| a.key.1 == 3).map(|a| a.look), Some(rail::Look::Waiting));
                assert!(ws.panes[&1].attention, "terminal press {press} ({control}) changes no other pane's attention (pane 1)");
            });
        }
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn a_question_answered_somewhere_else_is_no_longer_amber_at_the_next_tick(cx: &mut gpui_kit::TestAppContext) {
        use crate::workspace::popover_kit;

        let (_guard, _handle, workspace) = popover_kit::window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            let chat_info = pane_info(2, "cursio", Some(status_of(AgentState::Waiting, "Writer", "Permission: Write src/lib.rs?", "Draft migration", 1)));
            let chat_pane = attach_test_tab(&mut ws, &chat_info, "Writer", true, window, cx);
            let terminal = ws.panes[&chat_pane].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        crate::chat::Event::Reset,
                        crate::chat::Event::Hello { who: "Writer".into(), cwd: "/tmp/project".into(), ready: true, session: Some("s-writer".into()) },
                        crate::chat::Event::User { text: "Draft migration".into(), queued: false, files: Vec::new() },
                        crate::chat::Event::Started,
                        crate::chat::Event::Ask {
                            id: 7,
                            what: crate::chat::AskKind::Permission,
                            title: "Write src/lib.rs?".into(),
                            details: Vec::new(),
                            offers: vec!["Allow".into(), "Reject".into()],
                            shape: crate::chat::Shape::default(),
                        },
                    ],
                    cx,
                );
            });
            ws
        });

        let now = widgets::now();
        let mut spy = QueueSpy::new();

        // Tick 1: the question is open; the lane and its live pill are `Pill::Needs` (amber), with `"Needs you"` chip and `asking == 1`.
        let _ = _handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.open_overview_in(ViewMode::Timeline, window, cx);
                assert_eq!(spy.sync(ws, now, cx), 1);
                let agents = ws.agents(cx);
                assert_eq!(agents[0].look, rail::Look::Waiting);
                let (model, _) = ws.timeline_model(&agents, 30, cx);
                assert_eq!(model.counts.asking, 1);
                assert_eq!(model.lanes[0].state, Pill::Needs);
                assert_eq!(lane_chip(model.lanes[0].state), Some("Needs you"));
                assert_eq!(model.lanes[0].runs.last().map(|r| r.state), Some(Pill::Needs));
                let mut desc = String::new();
                ws.timeline_describe(ws.overview.as_ref().unwrap(), &agents, &mut desc, cx);
                assert!(desc.contains("timeline needs: 1\n"), "{desc}");
                assert!(desc.contains("needs"), "{desc}");
            });
        });

        // The question is answered somewhere else (e.g. the rail or another window), and the agent goes on working (`Look::Working`).
        workspace.update(cx, |ws, cx| {
            let ask_id = spy.queue.ordered()[0].id.clone();
            let taken = spy.answer(&ask_id, crate::waiting::Place::Rail, crate::waiting::Pick::Option(0), now);
            assert!(taken.is_ok());
            assert_eq!(spy.answers, 1);
            ws.note_answered_from(2, 7, "Rail", cx);
            let terminal = ws.panes[&2].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        crate::chat::Event::Answered { id: 7, label: Some("Allow".into()), ok: true },
                        crate::chat::Event::Working { doing: Some("Writing src/lib.rs".into()), secs: 3 },
                    ],
                    cx,
                );
                terminal.status = Some(status_of(AgentState::Working, "Writer", "Writing src/lib.rs", "Draft migration", 2));
            });
        });

        // Tick 2: at the very next tick, `Agent.look` is `Look::Working`, the pill is `Pill::Running` (no longer amber),
        // the lane chip is gone, and the header count is 0.
        let _ = _handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                if ws.open_view() != Some(ViewMode::Timeline) {
                    ws.open_overview_in(ViewMode::Timeline, window, cx);
                }
                assert_eq!(spy.sync(ws, now, cx), 0);
                let agents = ws.agents(cx);
                assert_eq!(agents[0].look, rail::Look::Working);
                let (model, _) = ws.timeline_model(&agents, 30, cx);
                assert_eq!(model.counts.asking, 0);
                assert_eq!(model.lanes[0].state, Pill::Running);
                assert_eq!(lane_chip(model.lanes[0].state), None);
                assert_eq!(model.lanes[0].runs.last().map(|r| r.state), Some(Pill::Running));
                let (needs_fill, _) = pill_colours(Pill::Needs, &ws.theme);
                let blend = turn_of(Pill::Needs, model.lanes[0].runs[0].state, Duration::ZERO, false, &ws.theme);
                assert_ne!(blend.fill, needs_fill, "no longer amber once settled");
                let mut desc = String::new();
                ws.timeline_describe(ws.overview.as_ref().unwrap(), &agents, &mut desc, cx);
                // The head says the bar's number (`Head`), and the bar counts a pane that rang until it is looked at: the answer came from
                // the rail, so the pane's bell is still on and the head says 1 although the lane is no longer amber. Looking at the pane
                // puts the bell out, and then nothing needs the person.
                assert_eq!(ws.board_alerts(&agents, cx).asking, 1, "the bar counts the pane that has not been looked at");
                assert!(desc.contains("timeline needs: 1\n"), "{desc}");
                ws.panes.get_mut(&2).unwrap().attention = false;
                let mut seen = String::new();
                ws.timeline_describe(ws.overview.as_ref().unwrap(), &agents, &mut seen, cx);
                assert!(seen.contains("timeline needs: 0\n"), "{seen}");
                assert!(desc.contains("running"), "{desc}");
            });
        });
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn several_asks_keep_the_windows_order_and_the_header_and_enter_key_go_to_the_question(cx: &mut gpui_kit::TestAppContext) {
        use crate::workspace::popover_kit;

        let (_guard, _handle, workspace) = popover_kit::window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            // Tab 0 (pane 1): working agent.
            let work_info = pane_info(1, "claude", Some(status_of(AgentState::Working, "Researcher", "Reading files", "Trace restore", 1)));
            attach_test_tab(&mut ws, &work_info, "Researcher", false, window, cx);
            // Tab 1 (pane 2): first asking agent.
            let ask1_info = pane_info(2, "codex", Some(status_of(AgentState::Waiting, "Writer", "Permission: Write migration?", "Draft migration", 1)));
            attach_test_tab(&mut ws, &ask1_info, "Writer", true, window, cx);
            // Tab 2 (pane 3): second asking agent.
            let ask2_info = pane_info(3, "omp", Some(status_of(AgentState::Waiting, "Reviewer", "Question: Which target?", "Review diff", 1)));
            attach_test_tab(&mut ws, &ask2_info, "Reviewer", true, window, cx);
            ws.active = 0;
            ws
        });

        // Order: `timeline_seats` (`family::lines`) places the two asking agents before the working agent.
        workspace.update(cx, |ws, cx| {
            let agents = ws.agents(cx);
            let (model, _) = ws.timeline_model(&agents, 30, cx);
            assert_eq!(model.counts.asking, 2);
            assert_eq!(model.lanes.iter().map(|l| l.key.1).collect::<Vec<_>>(), vec![2, 3, 1]);
        });

        // Header button (`timeline_needs_next`): from Tab 0, goes to the first asking pane (Tab 1, pane 2).
        let _ = _handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.open_overview_in(ViewMode::Timeline, window, cx);
                ws.timeline_needs_next(window, cx);
                assert_eq!(ws.open_view(), None);
                assert_eq!((ws.active, ws.tabs[1].focused), (1, 2));
                // Because `next_attention` skips the pane already in front, pressing the header button again from Tab 1 goes to Tab 2 (pane 3).
                ws.panes.get_mut(&2).unwrap().attention = true;
                ws.open_overview_in(ViewMode::Timeline, window, cx);
                ws.timeline_needs_next(window, cx);
                assert_eq!(ws.open_view(), None);
                assert_eq!((ws.active, ws.tabs[2].focused), (2, 3));
                // When the only question is in the pane already in front (pane 3), `end_overview` closes the overview and leaves pane 3 in front.
                ws.panes.get_mut(&2).unwrap().attention = false;
                let term2 = ws.panes[&2].terminal.clone();
                term2.update(cx, |t, _| {
                    t.status = Some(status_of(AgentState::Working, "Writer", "Writing migration", "Draft migration", 2));
                });
                ws.panes.get_mut(&3).unwrap().attention = true;
                ws.open_overview_in(ViewMode::Timeline, window, cx);
                ws.timeline_needs_next(window, cx);
                assert_eq!(ws.open_view(), None);
                assert_eq!((ws.active, ws.tabs[2].focused), (2, 3));
            });
        });

        // Keyboard `Enter` (`timeline_enter`) on a focused asking pill routes through `timeline_answer`; on an inert pill (`None`), it stays put.
        let _ = _handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.active = 0;
                ws.open_overview_in(ViewMode::Timeline, window, cx);
                {
                    let overview = ws.overview.as_ref().unwrap();
                    *overview.timeline.drawn.borrow_mut() = vec![vec![(Some(2), 100.0, true)], vec![(None, 100.0, true)]];
                    overview.timeline.at.set(Some((1, 0)));
                }
                assert!(ws.timeline_enter(window, cx), "inert asking pill consumes Enter");
                assert_eq!(ws.open_view(), Some(ViewMode::Timeline), "inert asking pill does not close the overview");
                assert_eq!(ws.active, 0);

                ws.overview.as_ref().unwrap().timeline.at.set(Some((0, 0)));
                assert!(ws.timeline_enter(window, cx));
                assert_eq!(ws.open_view(), None, "live asking pill closes the overview and reveals the pane");
                assert_eq!((ws.active, ws.tabs[1].focused), (1, 2));
            });
        });

        // Gone / outside asking agent: kept as a lane (`outside: false` in `Seat`), `timeline_pane` is `None`, and hover says `NOT_IN_PANE_TIP`.
        workspace.update(cx, |ws, cx| {
            let mut ghost = ws.agents(cx)[0].clone();
            ghost.key = (None, 99);
            ghost.name = "Outside".into();
            ghost.look = rail::Look::Waiting;
            ghost.outside = Some(rail::Outside { host: "iTerm".into(), cwd: None, resume: None, quiet_secs: None });
            let agents = vec![ghost];
            let (model, _) = ws.timeline_model(&agents, 30, cx);
            assert_eq!(model.lanes.len(), 1);
            assert_eq!(ws.timeline_pane(&model.lanes[0], &agents, cx), None);
            let now = widgets::now();
            let frame = Frame {
                now,
                raw_now: now,
                moves: false,
                story: false,
                keyed: None,
                turns: Vec::new(),
                chips: Vec::new(),
                arrivals: Vec::new(),
            };
            let (_, lines) = ws.timeline_hover(0, &model.lanes[0], 0, false, &frame);
            assert!(lines.iter().any(|line| line.contains(NOT_IN_PANE_TIP)), "{lines:?}");
        });
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn unmarked_parent_with_children_includes_its_feed_runs_in_timeline_model(cx: &mut gpui_kit::TestAppContext) {
        use crate::wire::{FeedEvent, FeedKind};
        use crate::workspace::popover_kit;

        let (_guard, _handle, workspace) = popover_kit::window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            let parent_info = pane_info(10, "claude", Some(status_of(AgentState::Done, "Lead", "Ready", "Coordinate", 1)));
            attach_test_tab(&mut ws, &parent_info, "Lead", false, window, cx);
            let child_info = pane_info(11, "codex", Some(status_of(AgentState::Working, "Builder", "Compiling", "Build", 2)));
            attach_test_tab(&mut ws, &child_info, "Builder", false, window, cx);
            ws.session.set_parent_for_test(11, Some(10));
            rail::set_parent(&(None, 11), Some((None, 10)));
            let now = widgets::now();
            ws.session.set_feed_for_test(
                10,
                vec![
                    FeedEvent { n: 2, pane: 11, name: "Builder".into(), kind: FeedKind::Finished, ago: 120, took: Some(180), said: None },
                    FeedEvent { n: 1, pane: 11, name: "Builder".into(), kind: FeedKind::Started, ago: 300, took: None, said: None },
                ],
                now,
            );
            ws
        });

        workspace.update(cx, |ws, cx| {
            assert!(!ws.session.is_manager(10));
            assert_eq!(ws.session.children_of(10), vec![11]);
            let agents = ws.agents(cx);
            let (model, _) = ws.timeline_model(&agents, 30, cx);
            let builder_lane = model.lanes.iter().find(|lane| lane.key.1 == 11).expect("child lane");
            assert!(
                builder_lane.runs.iter().any(|run| run.ended.is_some()),
                "unmarked parent's feed supplies past completed runs for its child lane: {:?}",
                builder_lane.runs
            );
        });
    }
}
