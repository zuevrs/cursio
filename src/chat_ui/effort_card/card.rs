//! The strip that stands under the rows of the model's menu, in the same panel (it stood in a card beside the lit `Effort` row until
//! `build43_effort_in_menu`, and was a tall block of `Faster` and `Smarter` over the ends of the track, the lit name, `Recommended` under the default, until the owner's
//! A868 to A874, as Zeron's and Synara's): ONE line for the head, the title and the lit level's name, with the arrow that puts the level back at its right where the agent has a
//! default of its own, and under it the thin track with a stop for each level the agent has and the handle, and at the top stop the show of the agent's look
//! (`vendors::effort_look`, drawn by `paint`). It draws no panel of its own: the menu's is the one it stands in.
//!
//! The kit's slider is only the behaviour here, as it was for the pill that this card replaces (`git log -- src/chat_ui/level_slider.rs`): its
//! track is what is pressed, its indicator the length the handle runs over, and what it says is the stop under the hand. Everything that is
//! seen is the canvas of `paint`, from colours that `colours` makes of the theme and the look. The card reads the LIVE settings of the agent
//! each frame, so what is drawn is what the engine believes: a choice is optimistic at once, and a level that the agent refuses goes back with
//! the agent's own words under the track.
//!
//! A choice goes the way a row's press does, `ChatView::set`: a press on the track or a stop, a drag that is let go, and the arrow keys each ask
//! the agent once for the stop they end on. A drag asks nothing until it lets go; the handle follows the hand between the stops and goes to the
//! nearest one. The menu stays open after the pointer has chosen, so that the choice is seen (and the show of the top stop with it); Return is
//! the end of the whole menu, as it is on a row, and Escape shuts the menu.
//!
//! Names for scripts: the block `chat-effort-card`, the track `chat-effort-track`, each stop's zone `chat-effort-stop-N` and also the name that
//! the rows of the list had (`chat-setting-{id}-{value}`), the handle `chat-effort-handle`, the title `chat-effort-title`, the lit level's name `chat-effort-name`,
//! the arrow `chat-effort-reset` (only where the agent has a default of its own), the agent's words about the lit level `chat-effort-note` (under the head, over
//! the track, and there only where some level has words) and its refusal `chat-effort-refusal` (under the track, only while there is one); the menu names the hairline
//! over the strip `chat-effort-rule`.

use super::arrival;
use super::colours::{self, Colours};
use super::drag;
use super::engine;
use super::glyph_fill;
use super::name::{self, Ink};
use super::paint::{self, CARD_PAD, CARD_W, Field, PAD, ShowFrame, TRACK_H, Track, Wave};
use super::rhythm::{self, Pace};
use super::stops::Stops;
use crate::chat::setting_notes::{Called, WHAT_THINKING};
use crate::chat_ui::*;
use crate::theme::Appearance;
use crate::vendors::{DEFAULT_EFFORT_LOOK, EffortLook};
use gpui_kit::base::actions::{Confirm, SelectDown, SelectLeft, SelectRight, SelectUp};
use gpui_kit::base::{Slider as Behaviour, SliderIndicator, SliderTrack};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::{Focusable, FontWeight, Hsla, Subscription};
use std::time::{Duration, Instant};
use crate::design::{Form, Shaped};

/// How much air the strip keeps over its head and under its track, in points: the strip is thin (the owner's A868 to A874, as Zeron's and Synara's), so this is less than the
/// `CARD_PAD` that it keeps at its sides.
pub const STRIP_PAD: f32 = 8.0;
/// The gap between the head of the strip and what follows it (the words of a level, the track).
const HEAD_GAP: f32 = 4.0;
/// The most `char`s of a level's name that the head says, with the ellipsis of a cut one among them. The head is 264 points wide inside the block;
/// the title, the gap and the arrow that puts the level back take some 80 of them, and the name is 15 points on a medium weight, some 8.5 a letter, so
/// 20 letters are about 170 points and leave air. The agents' own names are short (`Extra High`, `Provider default`: 16): the cut is for a name that
/// an agent gives in words, and it is made WHOLE (`shown_name`), because a name is drawn by the letter and a half letter is a picture of nothing.
pub const NAME_MOST: usize = 20;
/// How big the arrow that puts the level back on the agent's default is, a square with a chip's corner (`design::Form::Chip`).
const RESET: f32 = 22.0;
/// How tall the strip is where the agent words none of its levels: the air over the head and under the track, the head (the title and the lit level's name on ONE line, with the
/// arrow at its right), the gap and the track. The plan of the menu counts it (`newroom::menus`), and a window test holds the plan to the strip that is drawn.
pub const STRIP_BLOCK: f32 = 2.0 * STRIP_PAD + RESET + HEAD_GAP + TRACK_H;
/// The most lines of the agent's words about a level that the card has room for; a longer text is cut with an ellipsis. The agents' own are a clause of
/// a line or two at 264 points.
const TIP_LINES: usize = 3;

/// What the card tells the menu it stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardEvent {
    /// Return: the whole menu is done.
    Done,
    /// Up or Down: the keyboard goes back to the rows of the first menu, which are walked by this many (`-1`, `1`).
    Walk(isize),
}

/// Whose levels the card draws, and where a choice of it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aim {
    /// The Thread's own agent: the levels it says now, and a choice is asked of the agent at once (`ChatView::set`).
    Thread,
    /// Another agent's foot in the first menu (`model_menu::next_foot`), by the key and the name of its card: the levels it said the last time, and a choice is the word that its next Thread starts
    /// with (`ChatView::start_effort`), which asks nobody.
    Next { key: &'static str, name: String },
}

/// The look of the agent named `who`, from its card, or the default look where no card is its own.
pub fn look_of(who: &str) -> EffortLook {
    crate::vendors::acp_vendor(&[], who, false).map_or(DEFAULT_EFFORT_LOOK, |spec| spec.effort_look)
}

/// The asset of the agent's mark, which stands on the handle at the top stop; none where no card is the agent's own.
fn logo_of(who: &str) -> Option<&'static str> {
    crate::vendors::acp_vendor(&[], who, false).map(|spec| spec.logo).filter(|logo| !logo.is_empty())
}

/// A number that is the same for the same agent and differs between agents, so that a show is the agent's own and never one that changes at
/// each opening of the card (FNV-1a over the agent's name).
pub fn seed_of(who: &str) -> u64 {
    who.trim().to_ascii_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// The model control as the live settings of the agent say it NOW: the menu was made when it opened, and this is later.
fn live_control(view: &WeakEntity<ChatView>, cx: &App) -> Option<(String, chat_options::ModelControl)> {
    let chat = view.upgrade()?;
    let terminal = chat.read(cx).terminal.clone();
    let log = terminal.read(cx).chat()?;
    let mut footer = chat_options::footer(&log.who, &log.settings);
    // What the agent recommends is the card's `Recommended` stop (`Footer::recommend`).
    footer.recommend(&log.recommended);
    Some((log.who.clone(), footer.model?))
}

/// Where the zone of a stop ends and the next one begins, as a fraction of the way between the first stop and the last: halfway between the
/// two. A press is the stop whose zone it is in (the kit rounds the place of the pointer to the nearest stop), so these are the real pressed
/// zones, and the boxes that a script names are cut at the same places.
pub fn cuts(stops: usize) -> Vec<f32> {
    (0..stops.saturating_sub(1)).map(|ix| (ix as f32 + 0.5) / (stops - 1) as f32).collect()
}

/// What the agent said when it refused the level `value` of the setting `id` that was asked for when the Thread had `after` items: the words
/// of the red note that the engine puts at the end of the Thread (`changed` in `acp/engine/session.rs`: `{id} did not change to {value}: {the
/// agent's words}`, and `acp::tests::options` pins those words), with a capital. Only a note that came after the asking counts, so a refusal of
/// an earlier asking is no longer there once another level is asked for.
fn refusal_words(items: &[Item], id: &str, value: &str, after: usize) -> Option<String> {
    let lead = format!("{id} did not change to {value}: ");
    let said = items.get(after..)?.iter().rev().find_map(|item| match item {
        Item::Note { text, bad: true } => text.strip_prefix(&lead),
        _ => None,
    })?;
    let mut chars = said.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect())
}

/// A choice that this card made, kept until the agent has said what it makes of it.
struct Sent {
    index: usize,
    id: String,
    value: String,
    /// How many items the Thread had when it was asked: what the agent says of it comes after.
    after: usize,
    /// Whether the settings have said the level was taken.
    confirmed: bool,
    at: Instant,
}

/// The handle's move from one place to another.
#[derive(Clone, Copy)]
struct Glide {
    from: f32,
    to: f32,
    since: Instant,
}

/// The change of level that the characters of the fill are playing: the places the handle was sent from and to, and when (`glyph_fill::frame` says what the field
/// is at each moment of it, and `paint` draws that).
#[derive(Clone, Copy)]
struct Waving {
    from: f32,
    to: f32,
    since: Instant,
}

/// The sweep that brings the grid of the show in (`inwards`) or takes it out, how much of the track the grid covered when it began, and when.
#[derive(Clone, Copy)]
struct Sweep {
    inwards: bool,
    from: f32,
    since: Instant,
}

/// The card, a small view of its own so that it keeps the hand, the keys and the clock it is given between frames.
pub struct EffortCard {
    view: WeakEntity<ChatView>,
    /// Whose levels it draws (`control`).
    aim: Aim,
    live: LiveTheme,
    slider: Entity<SliderState>,
    focus: FocusHandle,
    /// Whether a key has been pressed in it: the ring of the focus is drawn only then, as for every control of the window.
    keys: bool,
    /// The stop under the hand while it holds the handle: nothing is sent until it lets go.
    hand: Option<usize>,
    /// The last level this card asked the agent for.
    sent: Option<Sent>,
    /// Where the handle was drawn last, 0 to 1 (none before the first frame, which puts it on the agent's level, so that a card that opens
    /// shows no glide from the left end), and the glide it is on.
    at: Option<f32>,
    glide: Option<Glide>,
    /// The wave of characters that the last change of level plays over the field of the fill, while it lasts (`glyph_fill::DURATION`).
    wave: Option<Waving>,
    /// The place of the fill that the characters were last made for, 0 to 1. A change of it is a change of level, however the handle came to it (a key, a click
    /// that puts the handle under the pointer at once, the hand, the agent), and it is what starts a wave.
    field_to: Option<f32>,
    /// The stop whose name is drawn, and when it came, while it is still coming out of its blur.
    name_stop: Option<usize>,
    name_since: Option<Instant>,
    /// The name and the ink that were drawn at the last frame, and the ones that a change of name replaced while the old word goes into its blur.
    name_was: Option<Named>,
    name_gone: Option<Named>,
    /// When the handle came to the top stop, which is time 0 of the show.
    top_since: Option<Instant>,
    /// Whether the handle was at the top stop at the last frame (none before the first one), how much of the track the grid of the show covers from
    /// the handle's end, and the sweep that is changing it: the grid is brought in and taken out, never switched.
    was_top: Option<bool>,
    cover: f32,
    sweep: Option<Sweep>,
    /// Whether the handle came to the top stop by a move that was seen, and not with the card as it opened: the burst, the ring and the sparks are for that.
    arrived: bool,
    /// The moment of the show that was drawn last while it ran, at which the grid that is being taken out stands still.
    frozen: f32,
    /// The handle's place and the time at the last frame, and the speed that the trail is drawn from (places a second: `drag::remembered` keeps a fast
    /// move and lets it thin out after a stop).
    last: Option<(Instant, f32)>,
    speed: f32,
    /// When the handle last moved or was held: the card asks for frames for `drag::AFTER_MOVE` after it, so that the trail thins out and the press settles.
    moved_at: Option<Instant>,
    /// Whether the hand held the handle at the last frame, and when it took it and when it let it go: the handle is smaller while it is held.
    was_held: bool,
    held_at: Option<Instant>,
    let_go_at: Option<Instant>,
    pace: Pace,
    /// How wide the card is made: `CARD_W`, or what the menu has room for in a pane under 300 points (`set_width`).
    width: f32,
    _events: Subscription,
    _watch: Subscription,
}

impl EventEmitter<CardEvent> for EffortCard {}

impl Focusable for EffortCard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EffortCard {
    pub fn new(view: WeakEntity<ChatView>, live: LiveTheme, stops: usize, aim: Aim, cx: &mut Context<Self>) -> Self {
        let slider = cx.new(|_| SliderState::new().min(0.0).max(stops.saturating_sub(1).max(1) as f32).step(1.0));
        let _events = cx.subscribe(&slider, |this, _, event: &SliderEvent, cx| match event {
            // The handle follows the hand and says the stop under it; nothing is asked of the agent yet.
            SliderEvent::Change(value) => {
                this.hand = Some(value.end().round() as usize);
                cx.notify();
            }
            // The hand lets go (a click is a press and a letting go, so a click is one choice too): the stop it let go on is the choice.
            SliderEvent::Release(value) => this.choose(value.end().round() as usize, cx),
        });
        let _watch = cx.observe(&slider, |_, _, cx| cx.notify());
        EffortCard {
            view,
            aim,
            live,
            slider,
            focus: cx.focus_handle(),
            keys: false,
            hand: None,
            sent: None,
            at: None,
            glide: None,
            wave: None,
            field_to: None,
            name_stop: None,
            name_since: None,
            name_was: None,
            name_gone: None,
            top_since: None,
            was_top: None,
            cover: 0.0,
            sweep: None,
            arrived: false,
            frozen: engine::STILL_T,
            last: None,
            speed: 0.0,
            moved_at: None,
            was_held: false,
            held_at: None,
            let_go_at: None,
            pace: Pace::default(),
            width: CARD_W,
            _events,
            _watch,
        }
    }

    /// The agent's name and its control as this card draws them: the live settings of the Thread's own agent, or what another agent said of its levels the last time, with the word that its next Thread
    /// starts with (`ChatView::next_foot`).
    fn control(&self, cx: &App) -> Option<(String, chat_options::ModelControl)> {
        match &self.aim {
            Aim::Thread => live_control(&self.view, cx),
            Aim::Next { key, name } => {
                let foot = self.view.upgrade()?.read(cx).next_foot(key, name, cx);
                (!foot.control.levels.is_empty()).then(|| (name.clone(), foot.control))
            }
        }
    }

    /// The menu's arrows have come to the block: the ring of its focus is drawn round the track from now on, as for a control that a key has
    /// reached (the keyboard itself is given by the menu, with the focus handle).
    pub fn hold(&mut self, cx: &mut Context<Self>) {
        self.keys = true;
        cx.notify();
    }

    /// The menu says how wide the card may be: `CARD_W` where the pane has room for it, less in a pane under 300 points (`model_menu::room_of`). The track, the
    /// words that stand under it and the lines of the agent's note follow. The card is drawn after the menu in the same frame, so nothing is asked for.
    pub fn set_width(&mut self, width: f32) {
        self.width = width;
    }

    /// Asks the agent for the stop at `index`, when it is not the one it has, the way a press on a row does (`ChatView::set`). The handle goes
    /// there at once and stays until the settings say it is there (or the agent refuses, or three seconds have passed).
    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        self.hand = None;
        // What was asked before, and what the agent said of it, is no longer what the card is about.
        self.sent = None;
        let Some((_, control)) = self.control(cx) else { return };
        let Some(stops) = Stops::of(&control) else { return };
        let Some(stop) = stops.stops.get(index) else { return };
        cx.notify();
        if index == stops.current {
            return;
        }
        let (id, value) = (stops.id.clone(), stop.value.clone());
        // The levels of another agent are the word that its next Thread starts with: the window writes it (`ChatView::start_effort`) and nobody is asked. The handle stays at the stop until the foot says it.
        if let Aim::Next { key, .. } = self.aim {
            if let Some(chat) = self.view.upgrade() {
                chat.update(cx, |chat, cx| chat.start_effort(key, value.clone(), cx));
            }
            self.sent = Some(Sent { index, id, value, after: 0, confirmed: false, at: rhythm::clock(cx) });
            return;
        }
        // The Thread says the level in the words of `/thinking`: a slider moved over five stops leaves one line, with the last (`ChatLog::note_setting`).
        let called = Called { what: WHAT_THINKING, title: stop.label.clone() };
        let Some(chat) = self.view.upgrade() else { return };
        // From where the agent's words will stand: its refusal takes the note of the level out of the Thread and stands in its place (`ChatLog::change_from`).
        let after = chat.read(cx).terminal.read(cx).chat().map_or(0, |log| log.change_from(&id, WHAT_THINKING));
        chat.update(cx, |chat, cx| chat.set(id.clone(), value.clone(), Some(called), cx));
        self.sent = Some(Sent { index, id, value, after, confirmed: false, at: rhythm::clock(cx) });
    }

    /// The stop the handle is at: under the hand while it holds the handle, at the level that was just asked for until the settings say it is
    /// the level, and at the agent's level.
    fn shown(&mut self, at: usize, refused: bool, now: Instant) -> usize {
        if let Some(hand) = self.hand {
            return hand;
        }
        let Some(sent) = self.sent.as_mut() else { return at };
        if sent.index == at {
            sent.confirmed = true;
        }
        // The agent has said no (and its note may come in the same frame as the settings that took the level back): the handle is where the
        // level is. A level that nothing has taken or refused in three seconds is no longer waited for either.
        if refused || sent.confirmed || now.saturating_duration_since(sent.at) > Duration::from_secs(3) { at } else { sent.index }
    }

    /// What the agent said when it refused the level that this card asked for last, with a capital.
    fn refusal(&self, cx: &App) -> Option<String> {
        // The agent of another tab is asked nothing, so it refuses nothing.
        if self.aim != Aim::Thread {
            return None;
        }
        let sent = self.sent.as_ref()?;
        let chat = self.view.upgrade()?;
        let terminal = chat.read(cx).terminal.clone();
        let log = terminal.read(cx).chat()?;
        refusal_words(&log.items, &sent.id, &sent.value, sent.after)
    }

    /// The stop the handle is at for the settings of this card's control now.
    fn stop_now(&mut self, stops: &Stops, cx: &App) -> usize {
        let refused = self.refusal(cx).is_some();
        self.shown(stops.current, refused, rhythm::clock(cx)).min(stops.top())
    }

    /// One stop towards more (`1`) or less (`-1`): an arrow key. At an end the key has nowhere to take the handle and nothing is sent.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some((_, control)) = self.control(cx) else { return };
        let Some(stops) = Stops::of(&control) else { return };
        let now = self.stop_now(&stops, cx);
        self.keys = true;
        let to = stops.step(now, by);
        if to != now {
            self.choose(to, cx);
        }
    }

    /// Home and End.
    fn jump(&mut self, to_top: bool, cx: &mut Context<Self>) {
        let Some((_, control)) = self.control(cx) else { return };
        let Some(stops) = Stops::of(&control) else { return };
        let now = self.stop_now(&stops, cx);
        self.keys = true;
        let to = if to_top { stops.top() } else { 0 };
        if to != now {
            self.choose(to, cx);
        }
    }

    /// Where the handle is drawn this frame, 0 to 1: under the hand while it holds the handle, else gliding to its stop where motion is wanted
    /// and on it at once where it is not. The first frame puts it on the agent's level: it glides only when a level changes under a card that is
    /// open, never from the left end as a card comes.
    fn placed(&mut self, target: f32, held: bool, motion: bool, now: Instant) -> f32 {
        let at = self.at.unwrap_or(target);
        if held || !motion {
            self.glide = None;
            self.at = Some(target);
            return target;
        }
        if self.glide.is_none_or(|glide| (glide.to - target).abs() > 1e-4) {
            if (at - target).abs() < 1e-4 {
                self.glide = None;
                self.at = Some(at);
                return at;
            }
            self.glide = Some(Glide { from: at, to: target, since: now });
        }
        let Some(glide) = self.glide else { return at };
        let elapsed = now.saturating_duration_since(glide.since);
        let here = if elapsed >= rhythm::GLIDE {
            self.glide = None;
            glide.to
        } else {
            rhythm::glided(glide.from, glide.to, elapsed)
        };
        self.at = Some(here);
        here
    }

    /// How much of the track the grid of the show covers this frame, 0 to 1 from the handle's end. The grid is brought in by a sweep as the handle
    /// comes to the top stop and taken out by one as it leaves, and a sweep that is turned round goes on from where it was. The first frame of a
    /// card, a window where motion is not wanted and one that is not in front have the grid there or not at once (`wanted` is false): a card never
    /// opens with a show that sweeps in.
    fn covered(&mut self, top: bool, wanted: bool, now: Instant) -> f32 {
        let first = self.was_top.replace(top).is_none();
        let goal = if top { 1.0 } else { 0.0 };
        if first || !wanted {
            (self.cover, self.sweep, self.arrived) = (goal, None, false);
            return goal;
        }
        match self.sweep {
            Some(sweep) if sweep.inwards == top => {}
            _ if (self.cover - goal).abs() < 1e-4 => self.sweep = None,
            _ => {
                self.sweep = Some(Sweep { inwards: top, from: self.cover, since: now });
                self.arrived = top;
            }
        }
        if let Some(sweep) = self.sweep {
            let since = now.saturating_duration_since(sweep.since).as_secs_f32();
            self.cover = if sweep.inwards { arrival::cover_in(sweep.from, since) } else { arrival::cover_out(sweep.from, since) };
            if (self.cover - goal).abs() < 1e-4 {
                (self.cover, self.sweep) = (goal, None);
            }
        }
        if !top {
            self.arrived = false;
        }
        self.cover
    }
}

/// What the head says of a level named `name`: the name whole where it has `NAME_MOST` chars at most, else its first whole grapheme clusters
/// (`graphemes::head`: never half a family of emoji, a flag or a letter with its accents) and an ellipsis in the last of the places, so that the
/// shown name is never longer than `NAME_MOST` chars either.
pub fn shown_name(name: &str) -> String {
    if name.chars().count() <= NAME_MOST {
        return name.to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(name, NAME_MOST - 1).trim_end())
}

/// A name as it was drawn: its words, whether it is the rainbow of a top word, and the colour it is when it is not.
#[derive(Clone)]
struct Named {
    label: String,
    rainbow: bool,
    flat: Hsla,
}

impl EffortCard {
    /// The name of the lit level: one sharp word, or, for the moments after a change, the new word coming out of its blur over the old one going into
    /// it. `t` is the show's clock, which turns the rainbow of a top word that has one.
    fn name_div(&self, now: &Named, age: Option<f32>, t: f32, theme: &Theme) -> Div {
        let ink = |named: &Named| {
            if named.rainbow {
                Ink::Rainbow { t, dark: theme.appearance == Appearance::Dark, card: theme.overlay }
            } else {
                Ink::Flat(named.flat)
            }
        };
        let sharp = name::Blur { sigma: 0.0, alpha: 1.0 };
        let Some(age) = age else { return div().flex().items_center().child(name::blurred(&now.label, ink(now), sharp)) };
        let old = self.name_gone.as_ref().zip(name::going(age)).map(|(old, blur)| name::gone(&old.label, ink(old), blur));
        div().relative().flex().items_center().child(name::blurred(&now.label, ink(now), name::coming(age))).children(old)
    }
}

impl Render for EffortCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.live.get();
        let Some((who, control)) = self.control(cx) else { return div().into_any_element() };
        let Some(stops) = Stops::of(&control) else { return div().into_any_element() };
        let (count, last) = (stops.len(), stops.top() as f32);
        self.slider.update(cx, |state, cx| {
            if state.max_value() != last {
                *state = SliderState::new().min(0.0).max(last).step(1.0).default_value(0.0);
                cx.notify();
            }
        });
        let look = look_of(&who);
        let now = rhythm::clock(cx);
        let motion = widgets::moves();

        // ---- where the handle is and which stop is named
        let refusal = self.refusal(cx);
        let shown = self.shown(stops.current, refusal.is_some(), now).min(stops.top());
        let held = self.hand.is_some();
        let target = if held { self.slider.read(cx).percentage().end.clamp(0.0, 1.0) } else { stops.place(shown) };
        let place = self.placed(target, held, motion, now);
        // How the handle moves: its speed (the trail and the lines of a fast move are drawn from it), whether it moved lately, and how long the hand has
        // held it or has let go of it (the press makes it smaller and the letting go brings it back).
        let dt = self.last.map_or(0.0, |(then, _)| now.saturating_duration_since(then).as_secs_f32());
        let instant = match self.last {
            Some((_, was)) if dt > 0.0 => ((place - was) / dt).clamp(-30.0, 30.0),
            _ => 0.0,
        };
        self.speed = drag::remembered(self.speed, instant, dt);
        self.last = Some((now, place));
        if held != self.was_held {
            (self.held_at, self.let_go_at) = if held { (Some(now), None) } else { (None, Some(now)) };
            self.was_held = held;
        }
        if held || instant.abs() > 0.01 {
            self.moved_at = Some(now);
        }
        let lately = self.moved_at.is_some_and(|at| now.saturating_duration_since(at) < drag::AFTER_MOVE);
        let since_of = |at: Option<Instant>| at.map(|at| now.saturating_duration_since(at).as_secs_f32());
        let (held_for, let_go_ago) = (since_of(self.held_at), since_of(self.let_go_at));
        let top = place >= paint::TOP_FROM;
        // The name is the one of the stop that the handle has COME TO, not of the one it was sent to: a press starts a glide of a seventh of a second and
        // the word changes where the glide ends, at the moment the show begins (`build73_effort_signatures`, t3: in the video the new word is blurred
        // 17 ms after the handle lands, it does not change at the press). Under the hand the name follows the stop under it, as before.
        let name_at = match self.name_stop {
            Some(was) if !held && self.glide.is_some() => was.min(stops.top()),
            // Under the hand the name follows the stop that the handle has COME TO: it changes once the handle is within a fifth of the way between two
            // stops of the new one, and not at the middle of the way (in a drag of 800 points a second that was 50 ms before the handle landed).
            Some(was) if held && was != shown && !name::comes_to(place, stops.place(shown), stops.place(1) - stops.place(0)) => was.min(stops.top()),
            _ => shown,
        };
        let stop = &stops.stops[name_at];
        let said = match (name_at == stops.top(), look.word) {
            (true, Some(word)) => word.to_string(),
            _ => stop.label.clone(),
        };
        // What is drawn is the cut name, and what is said to a screen reader (and to a script) is the whole one.
        let label = shown_name(&said);
        let named_now = Named { label: label.clone(), rainbow: look.rainbow && name_at == stops.top() && look.word.is_some(), flat: colours::colours(&theme, &look, stops.place(name_at)).name };
        if self.name_stop != Some(name_at) {
            self.name_gone = if motion { self.name_was.take() } else { None };
            self.name_since = (motion && self.name_stop.is_some()).then_some(now);
            self.name_stop = Some(name_at);
        }
        self.name_was = Some(named_now.clone());
        // How long ago the name changed, in seconds, while the word is still coming out of its blur (and the old one is still going into it).
        let name_for = self.name_since.map(|since| now.saturating_duration_since(since).as_secs_f32()).filter(|&age| age < name::TAKES);
        if name_for.is_none() {
            self.name_since = None;
            self.name_gone = None;
        }

        // ---- the clock of the show, and the one chain of callbacks that asks for the next frame
        // `notify::window_active` is the window's own answer, or what a script said with `active yes|no` (an offscreen window never gets the keyboard).
        let in_front = crate::notify::window_active(window);
        let running = motion && top && in_front;
        if top {
            self.top_since.get_or_insert(now);
        } else {
            self.top_since = None;
        }
        let since = self.top_since.map_or(Duration::ZERO, |began| now.saturating_duration_since(began));
        // A sweep is a motion too: a window that is not in front has its grid there or gone at once, as one that wants no motion does, and a sweep
        // that is under way when the window is left is carried to its end at once.
        let cover = self.covered(top, motion && in_front, now);
        // A change of level starts a wave of characters, however the handle came to the new stop: a key or the agent (the handle glides), a click or the hand
        // (the handle is under the pointer at once and glides nowhere). The wave runs from the place the characters were last made for to the new one. A card
        // that is first drawn has no wave (its characters never come in), and one that is hit while it waves starts again from the last place.
        let field_from = self.field_to.replace(target).unwrap_or(target);
        if motion && in_front && (target - field_from).abs() > 1e-4 {
            self.wave = Some(Waving { from: field_from, to: target, since: now });
        }
        // The wave is a motion too, for `glyph_fill::DURATION` and only while it is seen: a window that wants no motion or is not in front has the settled
        // field at once, and a field that is not changing asks for no frame.
        let waving = self.wave.filter(|_| motion && in_front).map(|wave| (wave, now.saturating_duration_since(wave.since).as_secs_f32())).filter(|&(_, t)| t < glyph_fill::DURATION);
        if waving.is_none() {
            self.wave = None;
        }
        let moving = motion && (self.glide.is_some() || name_for.is_some() || self.sweep.is_some() || lately || waving.is_some());
        let beat = rhythm::beat(running, since, moving);
        self.pace.ask(beat.frames, window, cx);
        if running {
            self.frozen = beat.t;
        }
        // What an arrival throws (the burst, the ring and the sparks) is drawn for its first moments after the handle came by a move that was seen.
        let came = since.as_secs_f32();
        let arrival = (self.arrived && top && motion && came < arrival::LONGEST).then_some(came);

        // ---- the colours
        // The name is coloured by the stop it names and the fill by where the handle is, which is between two stops while it glides or is held.
        let palette = {
            let (named_by, filled_by) = (colours::colours(&theme, &look, stops.place(shown)), colours::colours(&theme, &look, place));
            // The characters stand on the strip that the fill is, so their heaviest ink is the one that was picked against the strip where the handle IS.
            Colours { fill_from: filled_by.fill_from, fill_to: filled_by.fill_to, glyph_lit: filled_by.glyph_lit, ..named_by }
        };

        // ---- the head: the title and the name of the lit level at the left, and at the right the arrow that puts the level back on the agent's own
        // default: only where the agent has one (Claude's Default, Provider default, Auto) and the level is not that.
        let words = div()
            .flex()
            .items_baseline()
            .gap(px(S2))
            .min_w_0()
            .child(named(div().flex_none().text_size(px(MENU_WORDS)).text_color(theme.text_dim).child(tr!("Effort")), || "chat-effort-title".to_string()))
            .child(named(self.name_div(&named_now, name_for, beat.t, &theme).text_size(px(15.0)).font_weight(FontWeight::MEDIUM).min_w_0(), || "chat-effort-name".to_string()));
        let reset = stops.default.filter(|&default| default != shown).map(|default| {
            named(
                div()
                    .id("chat-effort-reset")
                    .flex_none()
                    .size(px(RESET))
                    .shaped(Form::Chip)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .map(|reset| crate::controls::fade_fill(reset, design::hover(&theme, Tone::Floating)))
                    .tooltip(widgets::tip(tr!("Back to the recommended level"), None, None, theme))
                    .role(gpui_kit::Role::Button)
                    .aria_label(tr!("Back to the recommended level"))
                    // A press on a stop and a press on the arrow are one choice: the level is asked of the agent once, and the handle goes there.
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.choose(default, cx);
                    }))
                    .child(glyph(assets::UNDO, crate::controls::ICON_SMALL, theme.text_dim)),
                || "chat-effort-reset".to_string(),
            )
        });
        let head = div().flex().items_center().gap(px(S2)).h(px(RESET)).child(words).child(div().flex_1()).children(reset);

        // ---- the track
        let cuts = cuts(count);
        let mut zones = Vec::new();
        for (ix, stop) in stops.stops.iter().enumerate() {
            let slug = crate::probe::slug(&stop.value, || "value".to_string());
            let zone = div().absolute().top_0().h_full();
            let zone = if ix == 0 { zone.left(px(-PAD)) } else { zone.left(relative(cuts[ix - 1])) };
            let zone = if ix == count - 1 { zone.right(px(-PAD)) } else { zone.right(relative(1.0 - cuts[ix])) };
            let id = stops.id.clone();
            let zone = named(zone, move || format!("chat-effort-stop-{ix}"));
            // A stop is no row of a side list, so it has no `chat-model-side-row-N`: the list of the Model row can be open beside the same menu,
            // and a script that presses its rows by those names must never find a stop of the same name.
            zones.push(named(zone, move || format!("chat-setting-{id}-{slug}")));
        }
        // The handle's own box, which a script presses or drags: the canvas draws it, and this says where it is.
        let handle = named(
            div().absolute().top(px((TRACK_H - paint::HANDLE) / 2.0)).left(relative(place)).ml(px(-paint::HANDLE / 2.0)).size(px(paint::HANDLE)),
            || "chat-effort-handle".to_string(),
        );
        let way = SliderIndicator::new(&self.slider).absolute().left(px(PAD)).right(px(PAD)).top_0().h_full().child(handle).children(zones);
        // How much of the track is the dark ground of the show and not the fill: the fill fades as the handle lands and the ground is all there from then
        // on; as the grid folds back (the handle has left) the ground stays until half of it is gone and the fill is back with the last of it.
        let ground = if top { arrival.map_or(1.0, |came| arrival::ground_in(came).max(arrival::ground_out(cover))) } else { arrival::ground_out(cover) };
        let drawn = Track {
            colours: palette,
            stops: count,
            default: stops.default,
            place,
            show: (top || cover > 0.0).then_some(ShowFrame { kind: look.show, seed: seed_of(&who), t: if top { beat.t } else { self.frozen }, cover, arrival, ground, alive: running, landed: self.arrived && top && motion, rainbow: look.rainbow }),
            shape: look.handle,
            logo: logo_of(&who),
            speed: if motion { self.speed } else { 0.0 },
            press: if motion { drag::press_scale(held_for, let_go_ago) } else { 1.0 },
            halo: if motion { drag::halo(held_for, let_go_ago) } else { f32::from(u8::from(held)) },
            field: Field {
                ramp: look.ramp,
                seed: seed_of(&who),
                family: self.view.upgrade().map(|view| view.read(cx).mono.clone()).unwrap_or_default(),
                wave: waving.map(|(wave, t)| Wave { from: wave.from, to: wave.to, t }),
            },
        };
        let body = Behaviour::new(&self.slider).w_full().h(px(TRACK_H)).child(named(
            SliderTrack::new(&self.slider).relative().w_full().h(px(TRACK_H)).cursor_pointer().child(paint::track(drawn)).child(way),
            || "chat-effort-track".to_string(),
        ));
        let ring = self.keys && self.focus.is_focused(window);
        let track = div().w_full().shaped(Form::Control).when(ring, |track| track.shadow(design::focus_ring(&theme))).child(body);

        // ---- the agent's own default is the dot on the track (`Track::default`) and the arrow in the head; no row of words says it again
        let wide = self.width;
        // The agent's words about the lit level stand UNDER THE HEAD, over the track: where some level has words the room is as tall as the tallest of them (each is laid out at the
        // width of the card's inside in a row that is cut at that width and drawn by nobody, so the row is as tall as the tallest and no more), so the card is as tall on
        // a level with short words or none as on one with long words, and the track never moves under the hand; where no level has words nothing is kept.
        let tips: Vec<SharedString> = stops.stops.iter().filter_map(|stop| stop.tip.clone()).map(SharedString::from).collect();
        let tip_of = |words: SharedString| {
            div().w(px(wide - 2.0 * CARD_PAD)).text_size(px(META)).line_height(px(MENU_SMALL_LINE)).text_color(theme.text_dim).line_clamp(TIP_LINES).text_ellipsis().child(words)
        };
        let tip = (!tips.is_empty()).then(|| {
            let lit = stop.tip.clone().map(SharedString::from);
            let room = div().invisible().w_full().flex().overflow_hidden().children(tips.into_iter().map(|words| tip_of(words).flex_none()));
            // The gap under the words is the one that stands over the track in every case (`HEAD_GAP`, below), so that the strip is as tall as the plan says: the strip's own height
            // and the room of the words, and nothing else (`newroom::menus::EFFORT_NOTE`).
            named(div().relative().w_full().child(room).children(lit.map(|words| div().absolute().top_0().left_0().child(tip_of(words)))), || "chat-effort-note".to_string())
        });
        // The agent's no to a level is worded under the track and only while it is there: the menu stands over its chip and grows up by its height, as
        // `a_level_that_the_agent_refuses_takes_the_handle_back_and_the_agents_words_stand_under_the_track` (`window_tests/effort_card.rs`) says.
        let refusal = refusal.map(|said| {
            named(div().w_full().min_h(px(16.0)).pt(px(HEAD_GAP)).text_size(px(META)).line_height(px(MENU_SMALL_LINE)).text_color(theme.danger).child(SharedString::from(said)), || "chat-effort-refusal".to_string())
        });

        // ---- the keys: one stop at a time, the ends. Up and Down give the keyboard back to the rows of the first menu, Return is the end of the
        // menu and so is Escape (the menu takes it: there is no card to shut first).
        let keys = cx.listener(|this, event: &KeyDownEvent, _, cx| {
            let key = event.keystroke.key.as_str();
            match key {
                // Tab does nothing here: the window root's Tab is taken away in this context (`app::bind_keys`), and what is above the card
                // does not get it either (a permission that waits would take the keyboard behind the open menu).
                "tab" => cx.stop_propagation(),
                "home" | "end" => {
                    cx.stop_propagation();
                    this.jump(key == "end", cx);
                }
                _ => {}
            }
        });
        let said = tr_f!("Effort, {said}", said = said);
        named(
            div()
                .id("chat-effort-body")
                .key_context("EffortCard")
                .track_focus(&self.focus)
                .on_key_down(keys)
                .on_action(cx.listener(|this, _: &SelectLeft, _, cx| {
                    cx.stop_propagation();
                    this.step(-1, cx);
                }))
                .on_action(cx.listener(|this, _: &SelectRight, _, cx| {
                    cx.stop_propagation();
                    this.step(1, cx);
                }))
                .on_action(cx.listener(|this, _: &SelectUp, _, cx| {
                    cx.stop_propagation();
                    this.keys = false;
                    cx.emit(CardEvent::Walk(-1));
                }))
                .on_action(cx.listener(|this, _: &SelectDown, _, cx| {
                    cx.stop_propagation();
                    this.keys = false;
                    cx.emit(CardEvent::Walk(1));
                }))
                .on_action(cx.listener(|_, _: &Confirm, _, cx| {
                    cx.stop_propagation();
                    cx.emit(CardEvent::Done);
                }))
                .role(gpui_kit::Role::Group)
                .aria_label(SharedString::from(said))
                .w(px(wide))
                .px(px(CARD_PAD))
                .py(px(STRIP_PAD))
                .flex()
                .flex_col()
                .child(head)
                .children(tip)
                .child(div().h(px(HEAD_GAP)))
                .child(track)
                .children(refusal),
            || "chat-effort-card".to_string(),
        )
        .into_any_element()
    }
}
