//! How much the model thinks, as a track that the menu of the model's chip holds under the models (design7: the owner chose A, and the
//! look of Codex's slider at its top level: a thick pill, a white knob, the lit level's name big over it, a glow at the top stop). It
//! reads the LIVE settings of the agent each frame, so what is drawn is what the engine believes: a change is optimistic at once, and a
//! level that the agent refuses snaps back with the agent's own words under the track.
//!
//! The kit's slider is only the behaviour here (its track is what is pressed, its indicator the length the knob runs over, and what it
//! says is the stop under the hand): everything that is seen is drawn by this file from the theme's colours.

use super::*;
use crate::controls;
use gpui_kit::base::{Slider as Behaviour, SliderIndicator, SliderTrack};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::{Animation, AnimationExt as _, BoxShadow, Hsla};
use std::time::{Duration, Instant};

// ---- which form the levels take ----

/// The most stops a track has: with more levels than this the stops would be closer than a finger is wide, and the rows of today say
/// them better.
pub(super) const MOST_STOPS: usize = 6;

/// How the levels that an agent offers are drawn in the menu of the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    /// A track with one stop for each level, the lit one named: three to six levels that go from less to more.
    Slider,
    /// One row with a switch, in the place of a track of two stops: the agent has two levels and one of them is off (Cursor's On and
    /// Off, omp's Off and Auto on a model that does not reason). `on` and `off` are the places of the two among the levels.
    Switch { on: usize, off: usize },
    /// The rows of before, a label and a row for each level: what has no order a track could show, or has more levels than it can hold.
    Rows,
}

/// What a level is called with the agent's letters and spaces taken out: `Extra High`, `extra-high` and `xhigh` are compared in words.
fn letters(text: &str) -> String {
    text.chars().filter(|ch| ch.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// How far up the scale a level is, from what the agents call theirs, or none where the words say no place on it (the agent's own
/// default, a name that nobody has used). A rank is only compared with the ranks of the same list: nothing is said of what the words mean
/// to the model, only that `low` comes before `high`.
fn rank_of(level: &chat_options::LevelRow) -> Option<u8> {
    [&level.value, &level.label].into_iter().find_map(|word| match letters(word).as_str() {
        "off" | "none" | "no" | "false" | "disabled" => Some(0),
        "minimal" | "min" | "minimum" | "lowest" => Some(1),
        "low" => Some(2),
        "medium" | "med" | "mid" | "moderate" => Some(3),
        "high" => Some(4),
        "xhigh" | "extrahigh" | "veryhigh" => Some(5),
        "max" | "maximum" | "highest" => Some(6),
        _ => None,
    })
}

/// Whether a level is the agent's own choice and not a point of the scale: `Default`, `Provider default` and `Auto`. It is a ring on the
/// track and not a dot, and it has no rank.
fn is_own_choice(level: &chat_options::LevelRow) -> bool {
    chat_options::is_usual(&level.label) || level.label.eq_ignore_ascii_case("auto")
}

/// Whether the levels go from less to more in the order that the agent lists them: every one that is not its own choice has a rank, and
/// the ranks rise. At least two have one, or there is no scale to put a track along.
fn in_order(levels: &[chat_options::LevelRow]) -> bool {
    let (mut before, mut ranked) = (None, 0);
    for level in levels.iter().filter(|level| !is_own_choice(level)) {
        let Some(rank) = rank_of(level) else { return false };
        if before.is_some_and(|before| rank <= before) {
            return false;
        }
        (before, ranked) = (Some(rank), ranked + 1);
    }
    ranked >= 2
}

/// Which form the levels of this model control take. Only what is in the agent's own list is drawn: a level is never made up, renamed or
/// put in another order.
pub(super) fn form_of(control: &chat_options::ModelControl) -> Form {
    let levels = &control.levels;
    // A list with no level lit has no place to put the knob.
    if control.levels_id.is_none() || !levels.iter().any(|level| level.current) {
        return Form::Rows;
    }
    match levels.len() {
        2 => {
            let off = |level: &chat_options::LevelRow| rank_of(level) == Some(0);
            match (off(&levels[0]), off(&levels[1])) {
                (true, false) => Form::Switch { on: 1, off: 0 },
                (false, true) => Form::Switch { on: 0, off: 1 },
                _ => Form::Rows,
            }
        }
        3..=MOST_STOPS if in_order(levels) => Form::Slider,
        _ => Form::Rows,
    }
}

/// The model control as the live settings of the agent say it NOW: the menu was made when it opened, and this is later.
fn live_control(view: &WeakEntity<ChatView>, cx: &App) -> Option<chat_options::ModelControl> {
    let chat = view.upgrade()?;
    let terminal = chat.read(cx).terminal.clone();
    let log = terminal.read(cx).chat()?;
    chat_options::footer(&log.who, &log.settings).model
}

/// What a model with two levels, one of them off, is to the menu: the option `Thinking`, which is on where the lit level is the other of
/// the two, and the level that a press on its row asks for (the other one). None for a control that is no such pair.
pub(super) fn option_of(control: &chat_options::ModelControl) -> Option<(chat_options::OtherControl, bool, String)> {
    let Form::Switch { on, off } = form_of(control) else { return None };
    let (on, off) = (&control.levels[on], &control.levels[off]);
    let option = chat_options::OtherControl {
        id: control.levels_id.clone().unwrap_or_default(),
        name: "Thinking".to_string(),
        kind: chat_options::OtherKind::Switch { on: on.current, on_value: on.value.clone(), off_value: off.value.clone() },
        note: None,
        rows: Vec::new(),
        chip: None,
        marked: false,
    };
    let next = if on.current { &off.value } else { &on.value };
    Some((option, on.current, next.clone()))
}

/// The row of the model chip's menu for a model with two levels, one of them off: `Thinking` and a switch, as every option that is a plain
/// on and off has in its menu (`cards::switch_item`: a press on the row sends the other level and shuts the menu). It is named
/// `chat-setting-{id}-switch`, as those are, and it has no glow: a switch is not a scale.
pub(super) fn switch_item(view: &WeakEntity<ChatView>, control: &chat_options::ModelControl, live: LiveTheme) -> PopupMenuItem {
    // `plan` gives this line only for a control that is a switch, and reads the same control.
    let Some((option, on, next)) = option_of(control) else { return PopupMenuItem::separator() };
    cards::switch_item(view, &option, on, &next, live)
}

// ---- where the stops are pressed

/// The knob is 32 points across and the pill it runs in 28 tall: the knob stands a little proud of the pill, as Codex's does.
const KNOB: f32 = 32.0;
const PILL: f32 = 28.0;
/// The height of the strip that the pill and the knob lie in, and of every stop's pressed zone: a little air round the knob for its shadow.
const REEL: f32 = 36.0;
/// How far the pill and the pressed strip reach beyond the first stop and the last: the knob's radius, so that the knob at an end is
/// inside the pill, and an end stop is pressed by 16 points of its own as well as by half a step (six stops over the least menu would
/// leave an end zone of 17 points without it, and a finger is 24).
const PAD: f32 = KNOB / 2.0;
/// The least the fill is drawn: as long as the pill is high, so that its left end is the half-circle that the pill's own end is. The kit
/// rounds a box's corners by at most half of its shorter side, so a fill of `PAD` (the first stop) had corners of 8 against the pill's 14:
/// they stood out round the knob there, and a little way from it (while the fill was shorter than the pill is high, the first 12 points
/// of the way) they stood out of the pill.
const FILL_LEAST: f32 = PILL;

/// Where the zone of a stop ends and the next one begins, as a fraction of the way between the first stop and the last: halfway between
/// the two. A press is the stop whose zone it is in (the kit rounds the place of the pointer to the nearest stop), so these are the real
/// pressed zones, and the boxes that a script names are cut at the same places.
fn cuts(stops: usize) -> Vec<f32> {
    (0..stops.saturating_sub(1)).map(|ix| (ix as f32 + 0.5) / (stops - 1) as f32).collect()
}

/// The zones of `stops` stops over a way of `way` points between the first and the last, as (left, width) from the left end of the pill:
/// the zones are side by side and fill the pill, the first and the last reaching `PAD` beyond their stops.
#[cfg(test)]
fn zones(stops: usize, way: f32) -> Vec<(f32, f32)> {
    let cuts = cuts(stops);
    (0..stops)
        .map(|ix| {
            let left = if ix == 0 { 0.0 } else { PAD + cuts[ix - 1] * way };
            let right = if ix == stops - 1 { PAD + way + PAD } else { PAD + cuts[ix] * way };
            (left, right - left)
        })
        .collect()
}

/// How long the fill is drawn for a knob at `place` (0 to 1) of a way of `way` points between the first stop and the last: from the pill's
/// left end to the knob's middle, and no less than `FILL_LEAST`.
#[cfg(test)]
fn fill_width(place: f32, way: f32) -> f32 {
    (PAD + place * way).max(FILL_LEAST)
}

/// The radius of the two left corners of a fill this long: `rounded_full` asks for a corner of any size and the kit cuts it to half of the
/// shorter side of the box (`Corners::clamp_radii_for_quad_size`), the fill being `PILL` high.
#[cfg(test)]
fn fill_corner(length: f32) -> f32 {
    length.min(PILL) / 2.0
}

// ---- MOCK (design13_slider_calm): three looks of the track, drawn for the owner; one is built clean when he has chosen

/// Which look the track has: today's, A (slim) or B (calm pill). `CURSIO_MOCK_LEVEL=a|b` says it; none is today's, so the app is today's
/// app unless the pictures ask. Nothing of this stays: the look that is chosen is built into the constants above and this goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Now,
    Slim,
    Calm,
}

fn look() -> Look {
    match std::env::var("CURSIO_MOCK_LEVEL").as_deref() {
        Ok("a") => Look::Slim,
        Ok("b") => Look::Calm,
        _ => Look::Now,
    }
}

/// What one look is made of, in points.
struct Shape {
    /// How thick the track is.
    track: f32,
    /// How big the knob is.
    knob: f32,
    /// How far the track and the pressed strip reach beyond the first stop and the last.
    pad: f32,
    /// How far the fill is drawn past the knob's middle.
    over: f32,
    /// The least the fill is long.
    least: f32,
    /// How big a stop's dot is.
    dot: f32,
}

impl Look {
    fn shape(self) -> Shape {
        match self {
            Look::Now => Shape { track: PILL, knob: KNOB, pad: PAD, over: 0.0, least: FILL_LEAST, dot: 7.0 },
            // The pill of today, and a knob that is inside it with a gap of two points all round it: the stops end where the pill's end
            // is a half-circle round the knob, and the fill ends in one too.
            Look::Calm => Shape { track: PILL, knob: PILL - 4.0, pad: PILL / 2.0, over: PILL / 2.0, least: 0.0, dot: 3.0 },
            Look::Slim => Shape { track: 6.0, knob: 20.0, pad: 10.0, over: 0.0, least: 6.0, dot: 4.0 },
        }
    }
}

/// What the part of the track that is not filled is: a well one step off the menu (`WELL`), or today's near-black well.
const WELL: f32 = 0.08;
/// The slim track is 6 points thick and its well one step more, so that a thin line is still a line on a paper scheme.
const WELL_SLIM: f32 = 0.12;
fn well_of(theme: &Theme, look: Look) -> Hsla {
    match look {
        Look::Now => theme.sunken,
        Look::Slim => crate::theme::mix(theme.overlay, theme.text, WELL_SLIM),
        Look::Calm => crate::theme::mix(theme.overlay, theme.text, WELL),
    }
}

/// The least that a mark on the track reads on what it lies on, as the web counts contrast (WCAG 1.4.11, the contrast audit's `MARK`),
/// and the little more that keeps a rounded colour over it.
const SEEN: f32 = 3.0;
const SLACK: f32 = 0.05;

/// What the fill is at its far end, for a knob at `place`: and never lighter than the white of the knob can be seen on.
const EASE: f32 = 1.0 / 3.0;
fn end_of(theme: &Theme, place: f32, look: Look) -> Hsla {
    let raw = match look {
        Look::Now => return fill_at(theme, place),
        Look::Calm => crate::theme::mix(fill_at(theme, place), theme.pick, EASE),
        Look::Slim => crate::theme::mix(theme.pick, glow_of(theme), if place >= 0.999 { 0.45 } else { 0.0 }),
    };
    crate::theme::readable(raw, theme.on_pick, SEEN + SLACK)
}

/// The ink of the lit level's name, for a look.
fn name_ink_of(theme: &Theme, place: f32, look: Look) -> Hsla {
    crate::theme::readable(end_of(theme, place, look), theme.overlay, 4.5)
}

/// How far the knob's white is taken towards the text, as little as it takes to read three to one on what it lies on.
fn ring_of(theme: &Theme, look: Look) -> Hsla {
    let on = [well_of(theme, look), theme.overlay];
    let mut step = 0.0;
    loop {
        let ring = crate::theme::mix(theme.on_pick, theme.text, step);
        if look == Look::Now || step >= 1.0 || on.iter().all(|ground| crate::theme::contrast(ring, *ground) >= SEEN + SLACK) {
            return ring;
        }
        step += 0.02;
    }
}

/// What lifts the knob: today's floating shadow, or a close soft one.
fn shadow_of(theme: &Theme, look: Look) -> Vec<BoxShadow> {
    if look == Look::Now {
        return knob_shadow(theme);
    }
    let dark = theme.appearance == crate::theme::Appearance::Dark;
    let black = |alpha: f32| gpui_kit::hsla(0.0, 0.0, 0.0, alpha);
    let cast = |down: f32, blur: f32, alpha: f32| BoxShadow {
        color: black(alpha),
        offset: gpui_kit::point(px(0.0), px(down)),
        blur_radius: px(blur),
        spread_radius: px(0.0),
        inset: false,
    };
    let mut shadow = if dark { vec![cast(1.0, 2.0, 0.40), cast(2.0, 6.0, 0.35)] } else { vec![cast(1.0, 2.0, 0.20), cast(2.0, 6.0, 0.16)] };
    shadow.push(design::edge_ring(ring_of(theme, look)));
    shadow
}

/// The ink of a stop's dot: on the fill (left of the knob) and on the well. It starts at the amounts of the design (white at 70 per cent
/// on the fill, the text at 35 per cent on the well) and is made stronger, two points at a time, only as far as it takes to read `SEEN`.
const DOT_ON_FILL: f32 = 0.70;
const DOT_ON_WELL: f32 = 0.35;
fn firmed(ink: Hsla, first: f32, ground: Hsla) -> Hsla {
    let mut alpha = first;
    while alpha < 1.0 && crate::theme::contrast(crate::theme::over(Hsla { a: alpha, ..ink }, ground), ground) < SEEN + SLACK {
        alpha = (alpha + 0.02).min(1.0);
    }
    Hsla { a: alpha, ..ink }
}
fn dot_of(theme: &Theme, look: Look, on_fill: bool) -> Hsla {
    match (look, on_fill) {
        (Look::Now, true) => theme.on_pick.opacity(0.85),
        (Look::Now, false) => theme.text_faint,
        (_, true) => firmed(theme.on_pick, DOT_ON_FILL, end_of(theme, 1.0, look)),
        (_, false) => firmed(theme.text, DOT_ON_WELL, well_of(theme, look)),
    }
}

// ---- the glow

/// The colour the track glows with at its top stop: the scheme's own `pick` turned a little way round the colour wheel (blue towards
/// violet) and made light, so that every scheme has a glow of its own colour and the themes are given nothing new.
fn glow_of(theme: &Theme) -> Hsla {
    Hsla { h: (theme.pick.h + 0.12).rem_euclid(1.0), s: theme.pick.s.clamp(0.55, 0.95), l: 0.70, a: 1.0 }
}

/// What the fill is at a place on the track, 0 at the first stop and 1 at the last: the plain `pick` low down, and more of the glow the
/// higher the knob is (by the square of the place, so that the middle of the track is still nearly `pick`).
fn fill_at(theme: &Theme, place: f32) -> Hsla {
    crate::theme::mix(theme.pick, glow_of(theme), place.clamp(0.0, 1.0).powi(2))
}

/// The ink of the lit level's name: the colour of the fill at its place, moved only as far as it takes to be read on the menu.
fn name_ink(theme: &Theme, place: f32) -> Hsla {
    crate::theme::readable(fill_at(theme, place), theme.overlay, 4.5)
}

/// Where the stars of the glow stand: their place along the fill (a fraction of its length, none near the knob that covers its end), how
/// far from the top of the pill, how big they are and how long one twinkle takes in milliseconds. A few, and always the same ones, so
/// that the glow is one picture and not a new one each time the knob goes to the top.
const STARS: [(f32, f32, f32, u64); 9] = [
    (0.05, 8.0, 2.0, 2600),
    (0.14, 19.0, 1.5, 3300),
    (0.25, 10.0, 2.5, 2900),
    (0.36, 20.0, 1.5, 3700),
    (0.47, 7.0, 2.0, 3100),
    (0.57, 18.0, 2.5, 2700),
    (0.68, 11.0, 1.5, 3500),
    (0.77, 20.0, 2.0, 3000),
    (0.86, 9.0, 2.5, 3400),
];

/// The stars of the slim track, which is 6 points thick: a few, small, and along its middle.
const STARS_SLIM: [(f32, f32, f32, u64); 5] = [(0.10, 1.0, 1.5, 2600), (0.28, 3.5, 1.5, 3300), (0.47, 1.5, 1.5, 2900), (0.66, 3.0, 1.5, 3700), (0.84, 1.0, 1.5, 3100)];

/// A star: a small light dot, still unless motion is wanted, and then it dims and returns, slowly (`widgets::moves()` is false for
/// reduced motion and in a scripted run, and a run that steps the clock by hand takes its pictures of the still one).
fn star(ix: usize, theme: &Theme, look: Look) -> AnyElement {
    let (at, top, size, period) = if look == Look::Slim { STARS_SLIM[ix] } else { STARS[ix] };
    // The stops are 3 points now and a star is to stay smaller than a stop, or the two are the same dots.
    let size = if look == Look::Calm { size * 0.75 } else { size };
    let rest = (0.55 + 0.15 * (ix % 3) as f32) * if look == Look::Slim { 0.8 } else { 1.0 };
    let dot = widgets::dot(theme.on_pick.opacity(rest), size).absolute().left(relative(at)).top(px(top));
    if !widgets::moves() || widgets::step_mode() {
        return dot.into_any_element();
    }
    dot.with_animation(("chat-level-star", ix), Animation::new(Duration::from_millis(period)).repeat(), move |dot, delta| {
        dot.opacity(0.35 + 0.65 * (1.0 - (delta * 2.0 - 1.0).abs()))
    })
    .into_any_element()
}

/// What lifts the knob off the track: what a floating thing casts, and the one line that a box has (`design::edge_ring`), so that a white
/// knob on a pale well is seen on a paper scheme too, where the shadow alone is faint.
fn knob_shadow(theme: &Theme) -> Vec<BoxShadow> {
    let mut shadow = design::shadow(theme, design::Tone::Floating);
    shadow.push(design::edge_ring(design::edge_on(theme, theme.on_pick)));
    shadow
}

// ---- the reset arrow

/// Where the reset arrow takes the knob: the agent's own choice if it has one on the track (`Default`, `Auto`, `Provider default`), else
/// the level that the Thread opened with if the track has it. None where the knob is there already.
fn reset_target(levels: &[chat_options::LevelRow], shown: usize, opened: Option<&str>) -> Option<usize> {
    let target = levels.iter().position(is_own_choice).or_else(|| opened.and_then(|value| levels.iter().position(|level| level.value == value)))?;
    (target != shown).then_some(target)
}

// ---- the slider in the menu

/// The row of the model chip's menu that holds the track. It cannot be chosen as a row (the track is what is pressed in it).
pub(super) fn slider_item(view: &WeakEntity<ChatView>, control: &chat_options::ModelControl, live: LiveTheme) -> PopupMenuItem {
    let (view, stops) = (view.clone(), control.levels.len());
    // The keyboard goes to the track as the menu opens, except in a menu that has a field to search in: that has it.
    let grab = !control.searchable;
    PopupMenuItem::element(move |window, cx| {
        let (view, live) = (view.clone(), live.clone());
        let state = window.use_keyed_state("chat-level-slider-state", cx, move |window, cx| LevelSlider::new(view, live, stops, grab, window, cx));
        named(div().w_full().child(state), || "chat-level-slider".to_string())
    })
    .disabled(true)
}

/// A choice that this track made, kept until the agent has said what it makes of it.
struct Sent {
    index: usize,
    id: String,
    value: String,
    /// How many items the Thread had when it was asked: what the agent says of it comes after.
    after: usize,
    /// Whether the settings have said the level was taken (the engine says so at once, before the agent answers).
    confirmed: bool,
    at: Instant,
}

/// The track, a small view of its own so that it keeps the hand and the keys it is given between frames.
pub(super) struct LevelSlider {
    view: WeakEntity<ChatView>,
    live: LiveTheme,
    slider: Entity<SliderState>,
    focus: FocusHandle,
    /// Whether a key has been pressed in it: the ring of the focus is drawn only then, as for every control of the window.
    keys: bool,
    /// The stop under the hand while it holds the knob: nothing is sent until it lets go.
    hand: Option<usize>,
    /// The last level this track asked the agent for.
    sent: Option<Sent>,
    _events: Subscription,
    _watch: Subscription,
}

impl LevelSlider {
    fn new(view: WeakEntity<ChatView>, live: LiveTheme, stops: usize, grab: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let slider = cx.new(|_| SliderState::new().min(0.0).max(stops.saturating_sub(1).max(1) as f32).step(1.0));
        let _events = cx.subscribe(&slider, |this, _, event: &SliderEvent, cx| match event {
            // The knob follows the hand and says the stop under it; nothing is asked of the agent yet.
            SliderEvent::Change(value) => {
                this.hand = Some(value.end().round() as usize);
                cx.notify();
            }
            // The hand lets go (a click is a press and a letting go, so a click is one choice too): the stop it let go on is the choice.
            SliderEvent::Release(value) => this.choose(value.end().round() as usize, cx),
        });
        let _watch = cx.observe(&slider, |_, _, cx| cx.notify());
        let focus = cx.focus_handle();
        if grab {
            let focus = focus.clone();
            window.defer(cx, move |window, cx| focus.focus(window, cx));
        }
        Self { view, live, slider, focus, keys: false, hand: None, sent: None, _events, _watch }
    }

    /// Asks the agent for the level at `index`, when it is not the one it has. The knob goes there at once and stays until the settings
    /// say it is there (or the agent refuses, or it is not sent).
    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        self.hand = None;
        // What was asked before, and what the agent said of it, is no longer what the track is about.
        self.sent = None;
        let Some(control) = live_control(&self.view, cx) else { return };
        let Some(level) = control.levels.get(index) else { return };
        cx.notify();
        if level.current {
            return;
        }
        let (id, value) = (control.levels_id.clone().unwrap_or_default(), level.value.clone());
        let Some(chat) = self.view.upgrade() else { return };
        let after = chat.read(cx).terminal.read(cx).chat().map_or(0, |log| log.items.len());
        let sent = chat.update(cx, |chat, cx| chat.tell(&chat::Input::Set { id: id.clone(), value: value.clone() }, cx));
        // What was not sent is not waited for: the note of the window says so, and the knob stays where the level is.
        self.sent = sent.then(|| Sent { index, id, value, after, confirmed: false, at: Instant::now() });
    }

    /// The stop the knob is at: under the hand while it holds the knob, at the level that was just asked for until the settings say it is
    /// the level, and at the agent's level.
    fn shown(&mut self, at: usize, refused: bool) -> usize {
        if let Some(hand) = self.hand {
            return hand;
        }
        let Some(sent) = self.sent.as_mut() else { return at };
        if sent.index == at {
            sent.confirmed = true;
        }
        // The agent has said no (and its note may come in the same frame as the settings that took the level back): the knob is where
        // the level is. A level that nothing has taken or refused in three seconds is no longer waited for either.
        if refused || sent.confirmed || sent.at.elapsed() > Duration::from_secs(3) { at } else { sent.index }
    }

    /// The stop the knob is at for the settings of this control now.
    fn stop_of_knob(&mut self, control: &chat_options::ModelControl, cx: &App) -> usize {
        let at = control.levels.iter().position(|level| level.current).unwrap_or(0);
        let refused = self.refusal(cx).is_some();
        self.shown(at, refused).min(control.levels.len().saturating_sub(1))
    }

    /// What the agent said when it refused the level that this track asked for last, with a capital (`refusal_words`).
    fn refusal(&self, cx: &App) -> Option<String> {
        let sent = self.sent.as_ref()?;
        let chat = self.view.upgrade()?;
        let terminal = chat.read(cx).terminal.clone();
        let log = terminal.read(cx).chat()?;
        refusal_words(&log.items, &sent.id, &sent.value, sent.after)
    }

    /// The level that the Thread opened with, for the reset arrow of an agent that has no level of its own choosing.
    fn opened(&self, id: &str, cx: &App) -> Option<String> {
        let chat = self.view.upgrade()?;
        chat.read(cx).opened_levels.borrow().get(id).cloned()
    }
}

/// What the agent said when it refused the level `value` of the setting `id` that was asked for when the Thread had `after` items: the
/// words of the red note that the engine puts at the end of the Thread (`changed` in `acp/engine/session.rs`: `{id} did not change to
/// {value}: {the agent's words}`, and `acp::tests::options` pins those words), with a capital. Only a note that came after the asking
/// counts, so a refusal of an earlier asking is no longer there once another level is asked for.
fn refusal_words(items: &[Item], id: &str, value: &str, after: usize) -> Option<String> {
    let lead = format!("{id} did not change to {value}: ");
    let said = items.get(after..)?.iter().rev().find_map(|item| match item {
        Item::Note { text, bad: true } => text.strip_prefix(&lead),
        _ => None,
    })?;
    let mut chars = said.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect())
}

/// What the track says of itself to a screen reader: what it is, the level that is lit, and the agent's words where it refused the one
/// that was asked for (which are drawn under the track, and would not be heard otherwise).
fn spoken(level: &str, refusal: Option<&str>) -> String {
    match refusal {
        Some(said) => format!("Thinking, {level}. Not changed: {said}"),
        None => format!("Thinking, {level}"),
    }
}

/// How wide the names under the two ends of the track may be, of the pill: the one that is longer than that is cut with an ellipsis.
const END_NAME: f32 = 0.46;

impl Render for LevelSlider {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.live.get();
        let Some(control) = live_control(&self.view, cx) else { return div().into_any_element() };
        let stops = control.levels.len();
        if stops < 2 {
            return div().into_any_element();
        }
        let last = (stops - 1) as f32;
        self.slider.update(cx, |state, cx| {
            if state.max_value() != last {
                *state = SliderState::new().min(0.0).max(last).step(1.0).default_value(0.0);
                cx.notify();
            }
        });
        let refusal = self.refusal(cx);
        let at = control.levels.iter().position(|level| level.current).unwrap_or(0);
        let shown = self.shown(at, refusal.is_some()).min(stops - 1);
        // Where the knob stands along its way: under the hand, wherever the hand has it (it goes between the stops); else on its stop.
        let place = match self.hand {
            Some(_) => self.slider.read(cx).percentage().end.clamp(0.0, 1.0),
            None => shown as f32 / last,
        };
        let level = &control.levels[shown];
        let id = control.levels_id.clone().unwrap_or_default();
        let top = place >= 0.999;
        let first = place <= 0.001;

        // ---- the head: the label, and the arrow back
        let reset = reset_target(&control.levels, shown, self.opened(&id, cx).as_deref());
        let back = match reset {
            Some(target) => {
                let words = control.levels[target].label.clone();
                let hint = if is_own_choice(&control.levels[target]) { "What the agent chooses" } else { "Where this Thread began" };
                let button = controls::small_button("chat-level-reset", assets::UNDO, theme)
                    .on(design::Tone::Floating)
                    .tooltip(widgets::tip_with(format!("Back to {words}"), hint.to_string(), theme))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.keys = false;
                        this.choose(target, cx);
                    }));
                named(button, || "chat-level-reset".to_string()).into_any_element()
            }
            // Where the arrow is not, its room is kept, so that nothing moves when it comes.
            None => div().flex_none().size(px(controls::ICON_BUTTON_SMALL)).into_any_element(),
        };
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(controls::HIT))
            .child(named(div().text_size(px(META)).text_color(theme.text_faint).child("Thinking"), || "chat-model-thinking".to_string()))
            .child(back);

        // ---- the name of the lit level, big, in the colour of its place; and the agent's words about it
        let name = named(
            div()
                .w_full()
                .h(px(24.0))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(16.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(name_ink_of(&theme, place, look()))
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(SharedString::from(level.label.clone())),
            || "chat-level-name".to_string(),
        );
        // Two lines are kept for the note when the agent words its levels, so that the block is as tall on a level with a short note as on
        // one with a long one (a note of its own height would move the track under the hand).
        let room = if control.levels.iter().any(|level| level.tip.is_some()) { 2.0 * MENU_SMALL_LINE } else { 0.0 };
        let note = level.tip.clone().filter(|_| room > 0.0).map(|tip| {
            named(
                div().w_full().min_h(px(room)).text_size(px(META)).line_height(px(MENU_SMALL_LINE)).text_color(theme.text_faint).text_center().child(SharedString::from(tip)),
                || "chat-level-note".to_string(),
            )
        });

        // ---- the track
        let look = look();
        let shape = look.shape();
        let (track_h, knob_d, pad) = (shape.track, shape.knob, shape.pad);
        let track_top = (REEL - track_h) / 2.0;
        let pill = div().absolute().left_0().right_0().top(px(track_top)).h(px(track_h)).rounded_full().bg(well_of(&theme, look));
        let from = fill_at(&theme, 0.0);
        // The fill runs from the pill's left end to the knob's middle (and `over` points beyond it), and is never shorter than the pill is
        // high (`FILL_LEAST`), so that its end is the pill's own. At the first stop the knob covers all of that end and there is no fill:
        // one drawn there has its edge under the knob's, and a hairline of it shows round the knob.
        let fill = (!first).then(|| {
            div()
                .absolute()
                .left(px(-pad))
                .right(relative(1.0 - place))
                .min_w(px(shape.least))
                .top(px(track_top))
                .h(px(track_h))
                .child(
                    named(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .h_full()
                            .right(px(-shape.over))
                            .rounded_full()
                            .bg(gpui_kit::linear_gradient(90.0, gpui_kit::linear_color_stop(from, 0.0), gpui_kit::linear_color_stop(end_of(&theme, place, look), 1.0))),
                        || "chat-level-fill".to_string(),
                    )
                    .when(top, |fill| fill.children((0..if look == Look::Slim { STARS_SLIM.len() } else { STARS.len() }).map(|ix| star(ix, &theme, look)))),
                )
        });
        // A notch for each stop that is not under the knob: a dot, and for the agent's own choice a ring.
        let mut notches = Vec::new();
        for (ix, level) in control.levels.iter().enumerate() {
            if ix == shown {
                continue;
            }
            let f = ix as f32 / last;
            let ink = dot_of(&theme, look, f < place);
            let size = if look == Look::Calm && is_own_choice(level) { 5.0 } else { shape.dot };
            let dot = div().absolute().top(px(REEL / 2.0 - size / 2.0)).left(relative(f)).ml(px(-size / 2.0)).size(px(size)).rounded_full();
            notches.push(if is_own_choice(level) { dot.border_1().border_color(ink) } else { dot.bg(ink) });
        }
        let knob = named(
            div()
                .absolute()
                .top(px((REEL - knob_d) / 2.0))
                .left(relative(place))
                .ml(px(-knob_d / 2.0))
                .size(px(knob_d))
                .rounded_full()
                .bg(theme.on_pick)
                .shadow(shadow_of(&theme, look)),
            || "chat-level-knob".to_string(),
        );
        // The zones that a press is a stop in: the boxes that a script names are these, cut where the kit cuts them (halfway between two
        // stops), the first and the last reaching `PAD` out over the ends of the way.
        let cuts = cuts(stops);
        let mut zones = Vec::new();
        for (ix, level) in control.levels.iter().enumerate() {
            let slug = crate::probe::slug(&level.value, || "value".to_string());
            let zone = div().absolute().top_0().h_full();
            let zone = if ix == 0 { zone.left(px(-pad)) } else { zone.left(relative(cuts[ix - 1])) };
            let zone = if ix == stops - 1 { zone.right(px(-pad)) } else { zone.right(relative(1.0 - cuts[ix])) };
            zones.push(named(zone, move || format!("chat-level-stop-{slug}")));
        }
        let way = SliderIndicator::new(&self.slider).absolute().left(px(pad)).right(px(pad)).top_0().h_full().children(fill).children(notches).child(knob).children(zones);
        let track = Behaviour::new(&self.slider).w_full().h(px(REEL)).child(
            named(SliderTrack::new(&self.slider).relative().w_full().h(px(REEL)).cursor_pointer().child(pill).child(way), || "chat-level-track".to_string()),
        );

        // ---- under the track: the names of its two ends (which way is more is never a guess), or the agent's words where it refused
        let said_to_a_reader = spoken(&level.label, refusal.as_deref());
        let ends = match refusal {
            Some(said) => named(
                div().w_full().min_h(px(16.0)).text_size(px(META)).line_height(px(MENU_SMALL_LINE)).text_color(theme.danger).text_center().child(SharedString::from(said)),
                || "chat-level-refusal".to_string(),
            ),
            None => {
                let end = |label: &str| div().max_w(relative(END_NAME)).whitespace_nowrap().overflow_hidden().text_ellipsis().child(SharedString::from(label.to_string()));
                named(
                    div()
                        .w_full()
                        .h(px(16.0))
                        .flex()
                        .justify_between()
                        .text_size(px(META))
                        .text_color(theme.text_faint)
                        .child(end(&control.levels[0].label))
                        .child(end(&control.levels[stops - 1].label)),
                    || "chat-level-ends".to_string(),
                )
            }
        };

        // ---- the keys: one stop at a time, the ends. Up, Down, Enter and Esc are the menu's: Esc shuts it and the keyboard goes back to where
        // it was as the menu opened, as for every menu of the window.
        let keys = cx.listener(|this, event: &KeyDownEvent, _, cx| {
            let key = event.keystroke.key.as_str();
            // Tab does nothing here: the window root's Tab is taken away in this context (`app::bind_keys`), and what is above the track
            // does not get it either (a permission that waits would take the keyboard behind the open menu).
            if key == "tab" {
                cx.stop_propagation();
                return;
            }
            let Some(control) = live_control(&this.view, cx) else { return };
            let stops = control.levels.len();
            if stops < 2 {
                return;
            }
            let now = this.stop_of_knob(&control, cx);
            let to = match key {
                "left" => now.saturating_sub(1),
                "right" => (now + 1).min(stops - 1),
                "home" => 0,
                "end" => stops - 1,
                _ => return,
            };
            this.keys = true;
            cx.stop_propagation();
            // At an end, or already asked for: the key has nowhere to take the knob, and nothing is sent.
            if to != now {
                this.choose(to, cx);
            }
        });
        let ring = self.keys && self.focus.is_focused(window);
        div()
            .id("chat-level-slider-body")
            // Tab and Shift-Tab are bound to nothing in this context (`app::bind_keys`): the window root would take the keyboard out of the
            // open menu to the first stop of the window and leave the menu open behind it, where Esc does not reach it. The menu is left by
            // Esc, which gives the keyboard back to where it was, or by a choice.
            .key_context("LevelSlider")
            .track_focus(&self.focus)
            .on_key_down(keys)
            .role(gpui_kit::Role::Group)
            .aria_label(SharedString::from(said_to_a_reader))
            .w(px(0.0))
            .min_w_full()
            .pt(px(S1))
            .pb(px(S2))
            .flex()
            .flex_col()
            .gap(px(S1))
            .rounded(px(design::R_SMALL))
            .when(ring, |block| block.shadow(design::focus_ring(&theme)))
            .child(head)
            .child(name)
            .children(note)
            .child(div().h(px(S1)))
            .child(track)
            .child(ends)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_options::fixtures;

    fn level(value: &str, label: &str, current: bool) -> chat_options::LevelRow {
        chat_options::LevelRow { value: value.into(), label: label.into(), tip: None, current }
    }

    /// The model control of a stand-in agent's settings, as the menu reads it.
    fn control(who: &str, said: &serde_json::Value) -> chat_options::ModelControl {
        chat_options::footer(who, &fixtures::learned(said)).model.expect("the agent has a model control")
    }

    /// A control of this id with these levels and the first one lit.
    fn with_levels(words: &[(&str, &str)]) -> chat_options::ModelControl {
        let mut control = control("Claude", &fixtures::claude_code());
        control.levels = words.iter().enumerate().map(|(at, (value, label))| level(value, label, at == 0)).collect();
        control
    }

    #[test]
    fn the_track_tells_a_screen_reader_the_level_and_the_agents_words_where_it_refused() {
        assert_eq!(spoken("Medium", None), "Thinking, Medium");
        assert_eq!(spoken("Medium", Some("No such level")), "Thinking, Medium. Not changed: No such level");
    }

    #[test]
    fn the_real_level_sets_of_the_agents_take_the_form_that_their_order_gives() {
        // The ring (`Default`, `Provider default`, `Auto`) is a stop of the agent's own choosing; what has an order along the way is a track.
        assert_eq!(form_of(&control("Claude", &fixtures::claude_code())), Form::Slider, "Claude: Default, Low, Medium, High, Max");
        assert_eq!(form_of(&control("Codex", &fixtures::codex())), Form::Slider, "Codex: Low, Medium, High, Extra High");
        assert_eq!(form_of(&control("Cursor", &fixtures::cursor_select())), Form::Slider, "Cursor with a select: Low, Medium, High");
        assert_eq!(form_of(&control("OpenCode", &fixtures::opencode())), Form::Slider, "OpenCode: Default, High, Max");
        assert_eq!(form_of(&control("pi", &fixtures::pi())), Form::Slider, "pi: Off to Xhigh, six stops");
        assert_eq!(form_of(&control("omp", &fixtures::omp_reasoning())), Form::Slider, "omp on a model that reasons: Off, Auto, Minimal to High");
        assert_eq!(form_of(&control("dsh", &fixtures::dsh())), Form::Slider, "a Provider default and Low, Medium, High");
        // Two levels with an Off in them are a switch, and which of the two is the on is said by their places.
        assert_eq!(form_of(&control("Cursor", &fixtures::cursor_boolean())), Form::Switch { on: 0, off: 1 }, "Cursor's On and Off");
        assert_eq!(form_of(&control("omp", &fixtures::omp_non_reasoning())), Form::Switch { on: 1, off: 0 }, "omp's Off and Auto on a model that does not reason");
    }

    #[test]
    fn what_a_track_cannot_say_is_the_rows_of_before() {
        let one_more = |mut control: chat_options::ModelControl, at: usize, value: &str| {
            control.levels.insert(at, level(value, value, false));
            control
        };
        // Seven levels are more than a finger is wide apart on a menu: the rows say them.
        let seven = with_levels(&[("off", "Off"), ("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh"), ("max", "Max")]);
        assert_eq!(seven.levels.len(), 7);
        assert_eq!(form_of(&seven), Form::Rows, "seven levels");
        assert_eq!(form_of(&with_levels(&[("off", "Off"), ("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh")])), Form::Slider, "six are the most");
        // A name that is on no scale, a level out of its place and two of the same height have no track to stand along.
        assert_eq!(form_of(&one_more(control("Claude", &fixtures::claude_code()), 2, "turbo")), Form::Rows, "a word that is on no scale");
        assert_eq!(form_of(&with_levels(&[("high", "High"), ("low", "Low"), ("medium", "Medium")])), Form::Rows, "high before low");
        assert_eq!(form_of(&with_levels(&[("low", "Low"), ("low2", "low"), ("high", "High")])), Form::Rows, "two lows");
        assert_eq!(form_of(&with_levels(&[("slow", "Slow"), ("fast", "Fast"), ("faster", "Faster")])), Form::Rows, "words of no order");
        // One level with a rank and a ring is no scale either.
        assert_eq!(form_of(&with_levels(&[("default", "Default"), ("auto", "Auto"), ("high", "High")])), Form::Rows, "a ring, a ring and one rank");
        // Two levels are a switch only where one of them is Off; Low and High are two rows, each a choice.
        assert_eq!(form_of(&with_levels(&[("low", "Low"), ("high", "High")])), Form::Rows, "two levels that are not on and off");
        assert_eq!(form_of(&with_levels(&[("off", "Off"), ("none", "None")])), Form::Rows, "two offs");
        // No level lit, no knob to put anywhere; no id, nothing to send.
        let mut unlit = control("Claude", &fixtures::claude_code());
        unlit.levels.iter_mut().for_each(|level| level.current = false);
        assert_eq!(form_of(&unlit), Form::Rows, "no level in use");
        let mut nameless = control("Claude", &fixtures::claude_code());
        nameless.levels_id = None;
        assert_eq!(form_of(&nameless), Form::Rows, "no id to send the choice under");
    }

    #[test]
    fn the_zones_of_two_to_six_stops_fill_the_pill_with_no_gap_and_each_is_a_finger_wide_over_the_least_menu() {
        // The least menu is 260 wide and its row 220: the pill is the row, and the stops stand between the two knob radii of it.
        let way = 220.0 - 2.0 * PAD;
        for stops in 2..=MOST_STOPS {
            let zones = zones(stops, way);
            assert_eq!(zones.len(), stops);
            let mut end = 0.0;
            for (ix, (left, width)) in zones.iter().enumerate() {
                assert!((left - end).abs() < 1e-3, "{stops} stops: zone {ix} begins where the one before ends");
                assert!(*width >= controls::HIT, "{stops} stops: zone {ix} is {width} points wide, a finger needs {}", controls::HIT);
                end = left + width;
            }
            assert!((end - (way + 2.0 * PAD)).abs() < 1e-3, "{stops} stops: the last zone ends with the pill");
        }
        // Without the knob's radius at the two ends, six stops would leave the first and the last under a finger: that is what `PAD` is for.
        let bare = (way / 5.0) / 2.0;
        assert!(bare < controls::HIT && bare + PAD >= controls::HIT, "an end zone is half a step, and with the pad a finger");
    }

    #[test]
    fn the_cuts_are_halfway_between_stops() {
        assert_eq!(cuts(3), vec![0.25, 0.75]);
        assert_eq!(cuts(2), vec![0.5]);
        assert_eq!(cuts(6).len(), 5);
        assert!(cuts(6).windows(2).all(|pair| pair[1] > pair[0]));
        assert!(cuts(1).is_empty() && cuts(0).is_empty());
    }

    #[test]
    fn the_fill_keeps_the_pills_own_end_so_that_no_corner_of_it_leaves_the_knob_at_the_first_stop_or_the_pill_after_it() {
        // At the first stop the knob's middle is `PAD` from the pill's end. A fill that ran to it was `PAD` long and `PILL` high, and the kit cuts
        // the corners of a box like that to 8 (half of its shorter side) where the pill ends in a half-circle of 14: the arc of a corner reached
        // 18 points from the knob's middle, 2 beyond the knob's radius, and showed as a hairline of blue round the knob.
        let knob_middle = (PAD, REEL / 2.0);
        // How far from the knob's middle the farthest point of the fill's upper left corner is: the corner's middle, and its radius more.
        let reach = |length: f32| {
            let corner = fill_corner(length);
            let middle = (corner, (REEL - PILL) / 2.0 + corner);
            (knob_middle.0 - middle.0).hypot(knob_middle.1 - middle.1) + corner
        };
        assert_eq!(fill_corner(PAD), 8.0, "a fill as long as the knob's radius has the small corners of a box");
        assert!((reach(PAD) - 18.0).abs() < 1e-4 && reach(PAD) > KNOB / 2.0, "and its corner is 2 points outside the knob: {}", reach(PAD));
        assert_eq!(fill_corner(FILL_LEAST), PILL / 2.0, "one as long as the pill is high has the half-circle that the pill ends in");
        assert!(reach(FILL_LEAST) <= KNOB / 2.0 + 1e-4, "and its end is inside the knob's circle at the first stop: {}", reach(FILL_LEAST));
        // At every place of the knob, on every width of menu that has a track (the pill is the row of the menu, 220 at the least): the end is the
        // pill's own, and a fill that is longer than the least ends at the knob's middle (so the stars, which stand at fractions of it, stay).
        for way in [188.0, 220.0, 300.0, 600.0] {
            for place in [0.0, 0.001, 0.01, 0.02, 0.05, 0.1, 0.25, 0.5, 1.0] {
                let length = fill_width(place, way);
                assert_eq!(fill_corner(length), PILL / 2.0, "the end of the fill is the pill's at {place} of a way of {way}: it is {length} long");
            }
            assert_eq!(fill_width(1.0, way), PAD + way, "at the top stop the fill still runs to the knob's middle");
            assert_eq!(fill_width(0.0, way), FILL_LEAST, "and where it is short it is the least");
        }
    }

    #[test]
    fn the_glow_is_the_schemes_own_colour_turned_and_the_name_is_read_on_every_scheme() {
        let rgb = |color: Hsla| {
            let rgb = color.to_rgb();
            (rgb.r, rgb.g, rgb.b)
        };
        for theme in crate::theme::schemes::all().iter().map(Theme::from_scheme) {
            let (low, pick) = (rgb(fill_at(&theme, 0.0)), rgb(theme.pick));
            assert!((low.0 - pick.0).abs() + (low.1 - pick.1).abs() + (low.2 - pick.2).abs() < 1e-3, "the lowest stop is the plain pick");
            assert_ne!(rgb(fill_at(&theme, 1.0)), pick, "the top stop glows with another colour than the pick");
            let turned = (glow_of(&theme).h - theme.pick.h).rem_euclid(1.0);
            assert!((turned - 0.12).abs() < 1e-3, "the glow is the pick turned by a fraction of the wheel, and nothing is added to the theme");
            for place in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let ink = name_ink(&theme, place);
                let seen = crate::theme::contrast(ink, theme.overlay);
                assert!(seen >= 4.4, "the name at {place} is read on the menu ({seen:.2}:1)");
            }
        }
    }

    /// MOCK: prints what the pictures cannot say, for each look and each of the 16 schemes (`cargo test mock_numbers -- --nocapture`).
    #[test]
    fn mock_numbers_of_the_three_looks_for_the_report() {
        use crate::theme::{contrast, mix, over};
        for look in [Look::Now, Look::Slim, Look::Calm] {
            println!("\nLOOK {look:?}\nscheme            well/menu  knob/well ring/well ring/menu knob/endTop knob/end.6 dot/well dotfill6 dotfillTop  name/menu  a(well) a(fill)");
            let shape = look.shape();
            for scheme in crate::theme::schemes::all() {
                let theme = Theme::from_scheme(&scheme);
                let well = well_of(&theme, look);
                let ring = ring_of(&theme, look);
                let knob = theme.on_pick;
                let way = 220.0 - 2.0 * shape.pad;
                // The worst colour under a dot on the fill, for a knob at `place`: the gradient is drawn over the fill's whole length.
                let under = |place: f32, stops: usize| {
                    let length = shape.pad + place * way + shape.over;
                    let (from, to) = (fill_at(&theme, 0.0), end_of(&theme, place, look));
                    (0..stops)
                        .map(|ix| ix as f32 / (stops - 1) as f32)
                        .filter(|f| *f < place - 0.01)
                        .map(|f| contrast(over(dot_of(&theme, look, true), mix(from, to, ((shape.pad + f * way) / length).clamp(0.0, 1.0))), mix(from, to, ((shape.pad + f * way) / length).clamp(0.0, 1.0))))
                        .fold(f32::MAX, f32::min)
                };
                println!(
                    "{:<16} {:>9.2} {:>10.2} {:>8.2} {:>8.2} {:>11.2} {:>10.2} {:>7.2} {:>9.2} {:>12.2} {:>10.2} {:>8.2} {:>8.2}",
                    scheme.id,
                    contrast(well, theme.overlay),
                    contrast(knob, well),
                    contrast(ring, well),
                    contrast(ring, theme.overlay),
                    contrast(knob, end_of(&theme, 1.0, look)),
                    contrast(knob, end_of(&theme, 0.6, look)),
                    contrast(over(dot_of(&theme, look, false), well), well),
                    under(0.6, 6),
                    under(1.0, 6),
                    contrast(name_ink_of(&theme, 0.6, look), theme.overlay),
                    dot_of(&theme, look, false).a,
                    dot_of(&theme, look, true).a,
                );
            }
        }
    }

    #[test]
    fn the_arrow_goes_back_to_the_agents_own_choice_or_to_where_the_thread_began_and_is_not_there_when_the_knob_is() {
        let claude = control("Claude", &fixtures::claude_code());
        let at = |value: &str| claude.levels.iter().position(|level| level.value == value).expect("a level of the agent");
        assert_eq!(reset_target(&claude.levels, at("high"), None), Some(at("default")), "Claude's Default is its own choice");
        assert_eq!(reset_target(&claude.levels, at("default"), None), None, "the knob is on it already");
        assert_eq!(reset_target(&claude.levels, at("high"), Some("low")), Some(at("default")), "the agent's own choice wins over where the Thread began");
        let pi = control("pi", &fixtures::pi());
        let at = |value: &str| pi.levels.iter().position(|level| level.value == value).expect("a level of the agent");
        assert_eq!(reset_target(&pi.levels, at("high"), Some("medium")), Some(at("medium")), "pi has no choice of its own: back to where the Thread began");
        assert_eq!(reset_target(&pi.levels, at("medium"), Some("medium")), None, "the knob is where the Thread began");
        assert_eq!(reset_target(&pi.levels, at("high"), None), None, "where the Thread began is not known");
        assert_eq!(reset_target(&pi.levels, at("high"), Some("turbo")), None, "where the Thread began is not on the track");
    }

    #[test]
    fn two_levels_with_an_off_are_the_option_thinking_and_a_press_asks_for_the_other_level() {
        // Cursor's On and Off: it is on, so the press asks for Off.
        let cursor = control("Cursor", &fixtures::cursor_boolean());
        let (option, on, next) = option_of(&cursor).expect("a pair with an off is an option");
        assert_eq!((option.name.as_str(), on, Some(option.id.as_str())), ("Thinking", true, cursor.levels_id.as_deref()));
        assert_eq!(next, cursor.levels.iter().find(|level| level.label.eq_ignore_ascii_case("off")).expect("an Off").value);
        // omp on a model that does not reason: Off is lit, so the press asks for Auto, the other of the two.
        let omp = control("omp", &fixtures::omp_non_reasoning());
        let (option, on, next) = option_of(&omp).expect("omp's Off and Auto are an option too");
        assert_eq!((option.name.as_str(), on, next.as_str()), ("Thinking", false, "auto"));
        // What is a track, or the rows of before, is no option.
        assert!(option_of(&control("Claude", &fixtures::claude_code())).is_none());
        assert!(option_of(&with_levels(&[("low", "Low"), ("high", "High")])).is_none(), "Low and High are two choices, not an on and an off");
    }

    #[test]
    fn the_agents_words_of_a_refusal_are_read_from_its_note_with_a_capital_and_only_when_they_came_after_the_asking() {
        let note = |text: &str, bad: bool| Item::Note { text: text.into(), bad };
        let items = vec![
            note("effort did not change to max: not on your plan", true),
            note("effort did not change to max: a plain note is no refusal", false),
            note("mode did not change to plan: no such mode", true),
        ];
        assert_eq!(refusal_words(&items, "effort", "max", 0).as_deref(), Some("Not on your plan"));
        assert_eq!(refusal_words(&items, "mode", "plan", 0).as_deref(), Some("No such mode"));
        assert_eq!(refusal_words(&items, "effort", "max", 1), None, "a note from before the asking is not the answer to it");
        assert_eq!(refusal_words(&items, "effort", "high", 0), None, "the words about another level are not this level's");
        assert_eq!(refusal_words(&items, "effort", "max", 9), None, "nothing came after the asking");
        let again = vec![note("effort did not change to max: first", true), note("effort did not change to max: second", true)];
        assert_eq!(refusal_words(&again, "effort", "max", 0).as_deref(), Some("Second"), "the last word of the agent is the one that stands");
    }

    #[test]
    fn the_agents_own_names_for_a_height_are_one_scale() {
        let rank = |value: &str, label: &str| rank_of(&level(value, label, false));
        assert_eq!(rank("xhigh", "Extra High"), Some(5), "Codex's name and its value are one height");
        assert_eq!(rank("", "Extra-High"), rank("", "extra high"), "spaces, dashes and capitals do not make a level");
        assert_eq!(rank("false", "Off"), Some(0));
        assert_eq!(rank("max", "Max"), Some(6));
        assert_eq!(rank("", "Provider default"), None, "an agent's own choice has no height");
        assert!(is_own_choice(&level("", "Provider default", false)) && is_own_choice(&level("default", "Default", false)) && is_own_choice(&level("auto", "Auto", false)));
        assert!(!is_own_choice(&level("off", "Off", false)) && !is_own_choice(&level("high", "High", false)));
    }
}
