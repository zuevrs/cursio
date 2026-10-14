//! The rail on the screen: a pill of glass at the edge with a circle for each
//! agent, and a card that opens beside it for the one that was picked.
//!
//! What the windows show is `RailState`; what the user does in them comes
//! back as `RailEvent`s, which the shell answers (it is the one that knows
//! the panes). `Host` is the shell's part: it keeps the state, and opens,
//! moves and closes the two windows as the agents come and go.

use crate::assets;
use crate::field::{Field, FieldEvent};
use crate::menu::Kind as MenuKind;
use crate::panel::{self, Look as PanelLook, Native, Shape};
use crate::rail::{
    self, ACTIVITY, Agent, CARD_WIDTH, Card, DOT, DOT_GAP, Dismissal, FOOTER, HEADER,
    HELPER, INSET, Key, LABEL, LINE, Look, OPTION, OPTION_GAP, PAD, PILL_PAD, PILL_WIDTH, REPLY,
    SECTION, Show, Side, Silence, TAIL_LINE, TAIL_PAD, Tally,
};
use crate::shell::Shell;
use crate::summon::Frame;
use crate::theme::Theme;
use crate::widgets::{self, Face};
use crate::workspace::{glyph, round_button};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::AppContext as _;
use gpui_kit::{
    Animation, AnimationExt as _, AnyWindowHandle, App, ClickEvent, Context, Entity, EventEmitter,
    FocusHandle, FontWeight, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, Render, SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription,
    Task, Transformation, Window, WindowId, div, percentage, px, relative, transparent_black,
    white,
};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

mod runs;

/// How round the card's corners are.
const RADIUS: f64 = 22.0;

/// What the user did in the rail.
#[derive(Clone, Debug, PartialEq)]
pub enum RailEvent {
    /// A circle: its card is shown, or put away when it is the one shown.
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
    /// then, and a test tells it. The notch the rail shrinks to opens for it.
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
    /// The pointer moved onto a circle while a card is already open: switch the
    /// open card to this agent without requiring another click.
    Peek(Key),
}

/// What the rail's windows show.
pub struct RailState {
    pub theme: Theme,
    pub mono: SharedString,
    pub agents: Vec<Agent>,
    pub card: Option<Card>,
    pub side: Side,
    /// The rail is the strip at the edge, not the pill: nothing wants the
    /// user, and the pointer is elsewhere.
    pub tucked: bool,
}

impl EventEmitter<RailEvent> for RailState {}

impl RailState {
    /// Whether the slot at `key` is pinned.
    #[cfg(test)]
    pub fn is_pinned(&self, key: &Key) -> bool {
        rail::is_pinned(key)
    }

    /// Whether the slot at `key` is muted.
    #[cfg(test)]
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
}

fn emit(state: &Entity<RailState>, event: RailEvent, cx: &mut App) {
    state.update(cx, |_, cx| cx.emit(event));
}

/// The colour that says how an agent is.
pub fn tone(look: Look, theme: &Theme) -> Hsla {
    match look {
        Look::Working => theme.accent,
        Look::Waiting => theme.waiting,
        Look::Done => theme.done,
        Look::Error => theme.danger,
        Look::Idle => theme.text_faint,
    }
}

fn wave(delta: f32) -> f32 {
    1.0 - (delta * 2.0 - 1.0).abs()
}

// ---- the pill ------------------------------------------------------------

pub struct Pill {
    state: Entity<RailState>,
    /// When the rings began to move: where they are in their turn follows
    /// from how long ago that was.
    since: Instant,
    /// Whether the rings are being moved. They move a step at a time, a few
    /// times a second: a ring that asked the window for every frame there is
    /// would cost the app more than all the rest of it.
    ticking: bool,
    _watch: Subscription,
}

/// How often the rings move: the system's own spinner moves as often, and a
/// ring that moved more often would cost more than it shows.
const TICK: Duration = Duration::from_millis(80);

/// How long a ring takes to turn, and to breathe once.
const TURN: Duration = Duration::from_millis(1100);
const BREATH: Duration = Duration::from_millis(1500);

impl Pill {
    pub fn new(state: Entity<RailState>, cx: &mut Context<Self>) -> Self {
        let watch = cx.observe(&state, |this, _, cx| {
            this.keep_moving(cx);
            cx.notify();
        });
        let mut this = Pill { state, since: Instant::now(), ticking: false, _watch: watch };
        this.keep_moving(cx);
        this
    }

    /// Whether any ring has something to show by moving.
    fn moving(&self, cx: &App) -> bool {
        self.state.read(cx).agents.iter().any(|agent| matches!(agent.look, Look::Working | Look::Waiting))
    }

    /// Starts the rings if there are some that move and they are still, and
    /// lets them stop when there are none.
    fn keep_moving(&mut self, cx: &mut Context<Self>) {
        if self.ticking || !self.moving(cx) {
            return;
        }
        self.ticking = true;
        self.since = Instant::now();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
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

/// How far into a turn of `period` the time is: from 0 to 1.
fn turn_of(clock: Duration, period: Duration) -> f32 {
    (clock.as_millis() % period.as_millis()) as f32 / period.as_millis() as f32
}

/// The same, in whole twelfths: a ring that turns does it in steps.
fn step_of(clock: Duration, period: Duration) -> f32 {
    (turn_of(clock, period) * 12.0).floor() / 12.0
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

/// How far in from the edge of its slot an agent's disc is: the width of the
/// ring that says how it is, and a gap of the glass between the two.
const RING: f32 = 2.0;
const RING_GAP: f32 = 2.0;

/// The disc of an agent in a slot of `size`, with the ring of how it stands
/// laid round it (the slot's own ring, so that the caller can move it).
fn avatar(agent: &Agent, size: f32, theme: Theme) -> gpui_kit::Div {
    let inset = RING + RING_GAP;
    // An agent that runs outside Cursio is a ring and no more: it is not Cursio's, and has no colour of its own to
    // show. One that is at work and has been quiet for long is dimmer still.
    // A computer that cannot be reached is the same ring, fainter still: it is no agent, and nothing is known of it.
    let faint = match (&agent.gone, &agent.outside) {
        (Some(_), _) => Some(0.4),
        (None, Some(outside)) => Some(if outside.quiet_secs.is_some() { 0.45 } else { 0.85 }),
        (None, None) => None,
    };
    if let Some(opacity) = faint {
        return div()
            .absolute()
            .top(px(inset))
            .left(px(inset))
            .size(px(size - inset * 2.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(theme.text_dim)
            .text_size(px((size - inset * 2.0) * 0.36))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.text_dim)
            .opacity(opacity)
            .child(SharedString::from(agent.monogram()));
    }
    widgets::disc(size - inset * 2.0, agent.tint(), face_of(agent), None, theme)
        .absolute()
        .top(px(inset))
        .left(px(inset))
        // An agent with nothing to say rests: its colour is a little quieter.
        .when(agent.look == Look::Idle, |this| this.opacity(0.78))
}

/// The disc of an agent at the head of its card: the one the pill has, with
/// the ring of how it stands standing still.
fn badge(agent: &Agent, tone: Hsla, theme: Theme) -> gpui_kit::Div {
    let size = HEADER as f32 - 2.0;
    let ring = match agent.look {
        Look::Working => Some(tone.opacity(0.55)),
        Look::Waiting | Look::Done | Look::Error => Some(tone),
        Look::Idle => None,
    };
    div().relative().size(px(size)).flex_none().child(avatar(agent, size, theme)).when_some(ring, |this, ring| {
        this.child(div().absolute().top_0().left_0().size(px(size)).rounded_full().border_2().border_color(ring))
    })
}

/// What lies over the head of a card in the colour of how its agent stands, and
/// fades out below it: the card says it before a word of it is read.
fn wash(tone: Hsla, theme: Theme) -> gpui_kit::Div {
    let strength = match theme.appearance {
        crate::theme::Appearance::Dark => 0.18,
        crate::theme::Appearance::Light => 0.10,
    };
    // It lies inside the border of the card, so its top corners are those of the card less the border.
    div()
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h(px(HEADER as f32 + INSET as f32 + 44.0))
        .rounded_t(px(RADIUS as f32 - 1.0))
        .bg(gpui_kit::linear_gradient(
            180.0,
            gpui_kit::linear_color_stop(tone.opacity(strength), 0.0),
            gpui_kit::linear_color_stop(tone.opacity(0.0), 1.0),
        ))
}

/// The colour of a limit's bar and arc, from how full it is and whether it is going faster than its time.
fn limit_tone(part: &crate::limits::Part, theme: &Theme) -> Hsla {
    if part.percent >= 90 {
        theme.danger
    } else if part.percent >= 75 || part.pace == crate::limits::Pace::Over {
        theme.warn
    } else {
        theme.ok
    }
}

/// The circle of an agent. A ring says how it is: one that turns for work,
/// one that breathes for a question, a still one for what is over, and a
/// radial gauge when the agent has told of its limits.
fn circle(
    ix: usize,
    agent: &Agent,
    chip: Option<&str>,
    selected: bool,
    theme: Theme,
    clock: Duration,
) -> Stateful<gpui_kit::Div> {
    let tone = tone(agent.look, &theme);
    let size = DOT as f32;
    let said = crate::limits::said_for(&agent.name);
    let primary = said.as_ref().and_then(|said| said.five.as_ref().or(said.week.as_ref()));
    let mut circle = div()
        .id(("agent", ix))
        .relative()
        .size(px(size))
        .flex_none()
        .rounded_full()
        .border_1()
        .border_color(if selected { theme.card_focus_border } else { gpui_kit::transparent_black() })
        // The one whose card is open is lifted off the glass, and marked at
        // its edge even when it has no ring of its own to show.
        .when(selected, |this| this.bg(theme.pill_active))
        .cursor_pointer()
        .hover(|style| style.bg(theme.pill_hover).border_color(theme.accent.opacity(0.65)))
        .active(|style| style.bg(theme.pill_active))
        .child(avatar(agent, size, theme));
    let quiet = agent.outside.as_ref().is_some_and(|outside| outside.quiet_secs.is_some());
    match agent.look {
        // One that is at work and has said nothing for long stands still: it may not be working at all.
        Look::Working if quiet => {
            if let Some(part) = primary {
                circle = circle.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size(px(size))
                        .child(crate::widgets::ring(part.percent, size, limit_tone(part, &theme))),
                );
            } else {
                circle = circle.child(
                    div().absolute().top_0().left_0().size(px(size)).rounded_full().border_2().border_color(tone.opacity(0.22)),
                );
            }
        }
        Look::Working => {
            circle = circle
                .child(match primary {
                    Some(part) => div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size(px(size))
                        .child(crate::widgets::ring(part.percent, size, limit_tone(part, &theme).opacity(0.42))),
                    None => div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size(px(size))
                        .rounded_full()
                        .border_2()
                        .border_color(tone.opacity(0.22)),
                })
                .child(
                    gpui_kit::svg()
                        .path(assets::ARC)
                        .size(px(size))
                        .absolute()
                        .top_0()
                        .left_0()
                        .text_color(tone)
                        .with_transformation(Transformation::rotate(percentage(step_of(clock, TURN)))),
                );
        }
        Look::Waiting => {
            let ring_alpha = if agent.is_muted() { 0.35 } else { 0.4 + 0.6 * wave(turn_of(clock, BREATH)) };
            circle = circle.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size(px(size))
                    .rounded_full()
                    .border_2()
                    .border_color(tone)
                    .opacity(ring_alpha),
            );
        }
        Look::Done | Look::Error => {
            circle = circle.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size(px(size))
                    .rounded_full()
                    .border_2()
                    .border_color(tone.opacity(0.9)),
            );
        }
        Look::Idle => {
            if let Some(part) = primary {
                circle = circle.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size(px(size))
                        .child(crate::widgets::ring(part.percent, size, limit_tone(part, &theme))),
                );
            }
        }
    }
    if agent.is_muted() {
        circle = circle.opacity(0.6);
    }
    // A small dot at twelve o'clock when the agent is over pace on its limit, or waiting / finished / failed.
    let top_dot = if agent.is_muted() {
        None
    } else if primary.is_some_and(|part| part.pace == crate::limits::Pace::Over) {
        Some(theme.warn)
    } else if matches!(agent.look, Look::Waiting | Look::Done | Look::Error) {
        Some(tone)
    } else {
        None
    };
    if let Some(dot_color) = top_dot && chip.is_none() {
        circle = circle.child(
            div()
                .absolute()
                .top(px(-2.0))
                .left(px(size / 2.0 - 3.5))
                .size(px(7.0))
                .rounded_full()
                .border_1()
                .border_color(theme.card)
                .bg(dot_color),
        );
    }
    // The computer it is on, when that is not this Mac: a few letters on the other corner, for the same pane number
    // and the same program on two computers are two circles that look alike.
    if let Some(chip) = chip {
        circle = circle.child(
            div()
                .absolute()
                .left(px(-5.0))
                .top(px(-4.0))
                .h(px(14.0))
                .min_w(px(14.0))
                .px(px(3.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_2()
                .border_color(theme.overlay)
                .bg(theme.text_dim)
                .text_size(px(8.0))
                .line_height(px(10.0))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.overlay)
                .child(SharedString::from(chip.to_string())),
        );
    }
    // The helpers it has at work (its subagents): how many, as a number on
    // the corner of its circle.
    let helpers = agent.helpers_at_work();
    if helpers > 0 {
        circle = circle.child(
            div()
                .absolute()
                .right(px(-4.0))
                .bottom(px(-4.0))
                .h(px(18.0))
                .min_w(px(18.0))
                .px(px(2.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_2()
                .border_color(theme.overlay)
                .bg(theme.accent)
                .text_size(px(9.5))
                .line_height(px(12.0))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.on_fill)
                .child(SharedString::from(helpers.min(99).to_string())),
        );
    } else {
        // Under the circle, when no helper badge stands there: how much of the primary limit is used (`39%`), or how
        // long the agent has been at its state (`2m`).
        let sub = primary
            .map(|part| (format!("{}%", part.percent), limit_tone(part, &theme)))
            .or_else(|| (agent.look != Look::Idle && agent.for_secs >= 60).then(|| (rail::brief(agent.for_secs), theme.text_dim)));
        if let Some((words, color)) = sub {
            circle = circle.child(
                div()
                    .absolute()
                    .left(px(-4.0))
                    .right(px(-4.0))
                    .bottom(px(-5.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .h(px(13.0))
                            .px(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .border_1()
                            .border_color(theme.card_border)
                            .bg(theme.card)
                            .text_size(px(8.5))
                            .line_height(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color)
                            .child(SharedString::from(words)),
                    ),
            );
        }
    }
    circle
}

/// The mark of an agent in the notch: a ring that turns for work, a dot that
/// breathes for a question, a still one for what is done (green) or failed
/// (red), and a ring left empty for one that has said nothing.
fn mark(agent: &Agent, theme: Theme, clock: Duration) -> gpui_kit::Div {
    let tone = tone(agent.look, &theme);
    let size = rail::MARK as f32;
    let slot = div().relative().size(px(size)).flex_none();
    match agent.look {
        Look::Working => slot
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size(px(size))
                    .rounded_full()
                    .border_2()
                    .border_color(tone.opacity(0.25)),
            )
            .child(
                gpui_kit::svg()
                    .path(assets::ARC)
                    .size(px(size))
                    .absolute()
                    .top_0()
                    .left_0()
                    .text_color(tone)
                    .with_transformation(Transformation::rotate(percentage(step_of(clock, TURN)))),
            ),
        Look::Waiting => slot.child(
            div()
                .absolute()
                .top(px(1.5))
                .left(px(1.5))
                .size(px(size - 3.0))
                .rounded_full()
                .bg(tone)
                .opacity(0.45 + 0.55 * wave(turn_of(clock, BREATH))),
        ),
        Look::Done | Look::Error => slot.child(
            div().absolute().top(px(1.5)).left(px(1.5)).size(px(size - 3.0)).rounded_full().bg(tone),
        ),
        Look::Idle => slot.child(
            div()
                .absolute()
                .top(px(1.5))
                .left(px(1.5))
                .size(px(size - 3.0))
                .rounded_full()
                .border_2()
                .border_color(tone.opacity(0.8)),
        ),
    }
}

/// The notch the rail shrinks to when nothing wants the user: a tab of glass
/// against the edge with a mark for each agent, so that how many there are and
/// how each is can be seen without the rail opening. The pointer on it opens
/// it into the pill. The tab is a capsule of which the half at the edge is not
/// in the window: what is seen is flat against the screen, and round inward.
fn notch(agents: &[Agent], side: Side, theme: Theme, clock: Duration) -> gpui_kit::Div {
    let (shown, more) = rail::marks(agents.len());
    let r = rail::NOTCH as f32 / 2.0;
    let tab = div()
        .absolute()
        .top(px(PAD as f32))
        .w(px(rail::NOTCH as f32 + r))
        .h(px(rail::notch_height(agents.len()) as f32))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(rail::MARK_GAP as f32))
        .rounded(px(r))
        .border_1()
        .border_color(theme.card_border);
    // The room for the marks is what is seen: the half at the edge is not.
    let tab = match side {
        Side::Left => tab.left(px(-r)).pl(px(r)),
        Side::Right => tab.right(px(-r)).pr(px(r)),
    };
    tab.children(agents.iter().take(shown).map(|agent| mark(agent, theme, clock))).when(more > 0, |this| {
        this.child(
            div()
                .size(px(rail::MARK as f32))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(9.0))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.text_dim)
                .child(SharedString::from(format!("+{}", more.min(99)))),
        )
    })
}

impl Render for Pill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let theme = state.theme;
        let agents = state.agents.clone();
        let open = state.card.as_ref().map(|card| card.agent.key.clone());
        let (tucked, side) = (state.tucked, state.side);
        let (shown, more) = rail::seats(agents.len());
        let pill = self.state.clone();
        let clock = self.since.elapsed();

        // Where the pointer is, the shell looks for itself: a window that is
        // not the one in front, and is redrawn all the time, is told by the
        // toolkit that the pointer is on it long after it has left.
        let root = div().id("rail").size_full();
        // The button went down where nothing is to be clicked: the rail may
        // be taken along the edge from here.
        let root = root.on_mouse_down(MouseButton::Left, {
            let pill = pill.clone();
            move |_, _, cx| emit(&pill, RailEvent::Grab, cx)
        });
        if tucked {
            // The notch lies against the edge, and its window has no margin there.
            return root.relative().overflow_hidden().child(notch(&agents, side, theme, clock));
        }

        let chips = rail::host_chips(&agents);
        let circles = agents.iter().take(shown).enumerate().map(|(ix, agent)| {
            let key = agent.key.clone();
            let selected = open.as_ref() == Some(&key);
            let pill = pill.clone();
            let hover_pill = pill.clone();
            let hover_key = key.clone();
            circle(ix, agent, chips[ix].as_deref(), selected, theme, clock)
                .on_hover(move |&hovered, _, cx| {
                    if hovered {
                        emit(&hover_pill, RailEvent::Peek(hover_key.clone()), cx);
                    }
                })
                .on_click(move |_: &ClickEvent, _, cx| {
                    emit(&pill, RailEvent::Pick(key.clone()), cx)
                })
        });

        let rest = div()
            .size(px(DOT as f32))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(theme.chip)
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.text_dim)
            .child(SharedString::from(format!("+{more}")));

        // The edge facing the screen has a crisp docked spine, while the inner side rounds out toward the card.
        let spine = div()
            .absolute()
            .top(px(14.0))
            .bottom(px(14.0))
            .w(px(2.0))
            .rounded_full()
            .bg(if open.is_some() { theme.accent.opacity(0.45) } else { theme.card_border });
        let spine = match side {
            Side::Left => spine.left(px(0.0)),
            Side::Right => spine.right(px(0.0)),
        };

        let capsule = div()
            .relative()
            .w(px(PILL_WIDTH as f32))
            .h(px(rail::pill_height(agents.len()) as f32))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .py(px(PILL_PAD as f32 - 1.0))
            .rounded_full()
            .border_1()
            .border_color(theme.card_border)
            .bg(theme.card)
            .child(spine)
            .when(shown > 0, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(DOT_GAP as f32))
                        .children(circles)
                        .when(more > 0, |this| this.child(rest)),
                )
            });

        root.p(px(PAD as f32)).child(div().size_full().flex().flex_col().items_center().child(capsule))
    }
}

// ---- the card ------------------------------------------------------------

pub struct CardView {
    state: Entity<RailState>,
    field: Entity<Field>,
    /// Where the keyboard is while the reply is not being typed: the keys
    /// that answer, and go from one agent to the next, are heard here.
    focus: FocusHandle,
    /// The agent the field was made ready for, and whether it is asked for words of the user's own.
    prepared: Option<(Key, bool)>,
    _subscriptions: Vec<Subscription>,
}

impl CardView {
    pub fn new(state: Entity<RailState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let theme = state.read(cx).theme;
        let field = cx.new(|cx| Field::new("Reply", theme, 12.5, window, cx));
        let subscriptions = vec![
            cx.observe_in(&state, window, |this, _, window, cx| this.prepare(window, cx)),
            cx.subscribe(&field, |_, _, _: &FieldEvent, cx| cx.notify()),
        ];
        let focus = cx.focus_handle();
        let mut this = CardView { state, field, focus, prepared: None, _subscriptions: subscriptions };
        this.prepare(window, cx);
        cx.defer_in(window, |this, window, cx| {
            let focus = this.focus.clone();
            window.focus(&focus, cx);
        });
        this
    }

    /// Readies the reply for the agent that is shown: what was typed for
    /// another is not for this one.
    fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let theme = state.theme;
        let Some(card) = &state.card else {
            self.prepared = None;
            cx.notify();
            return;
        };
        let key = card.agent.key.clone();
        // An agent that asks for words of the user's own (omp's `Other (type your own)`) is answered in the field.
        let own = card.menu.as_ref().is_some_and(|menu| menu.kind == MenuKind::Text);
        let placeholder = if own { "Your own answer".to_string() } else { format!("Reply to {}", card.agent.title()) };
        if self.prepared.as_ref() != Some(&(key.clone(), own)) {
            self.prepared = Some((key, own));
            self.field.update(cx, |field, cx| {
                field.clear(window, cx);
                field.set_placeholder(placeholder, window, cx);
            });
        }
        self.field.update(cx, |field, cx| field.set_theme(theme, cx));
        cx.notify();
    }

    /// Types in the reply, as the input method would.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.type_text(text, window, cx));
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
        let has_text = !self.field.read(cx).text().trim().is_empty();
        let can_reveal = card_enter_reveals(&key, has_text);
        let event = if let Some(choice) = card.menu.as_ref().and_then(|menu| rail::choice_of(menu, said)) {
            Some(RailEvent::Answer(key, choice))
        } else {
            match said {
                "j" | "down" => Some(RailEvent::Step(1)),
                "k" | "up" => Some(RailEvent::Step(-1)),
                "e" if can_clear => Some(RailEvent::Clear(key)),
                // A reply that was written is sent by the key that sends it; Schedules has no reply field.
                "enter" if can_reveal => Some(RailEvent::Reveal(key)),
                "r" if key.1 != crate::runs_inbox::ENTRY => {
                    cx.stop_propagation();
                    self.take_keyboard(true, window, cx);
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
        self.field.update(cx, |field, cx| field.clear(window, cx));
        emit(&self.state, RailEvent::Reply(key, text), cx);
    }
}

/// The keys the card answers to, in a few words for its corner.
fn hint_of(card: &Card) -> String {
    let mut parts: Vec<String> = Vec::new();
    match &card.menu {
        Some(menu) => parts.push(match (menu.kind, menu.options.len()) {
            (MenuKind::Text, _) => "r type it \u{b7} 1 back".to_string(),
            (MenuKind::YesNo, _) => "y/n answer".to_string(),
            (_, 1) => "1 answer".to_string(),
            (_, many) => format!("1\u{2013}{} answer", many.min(9)),
        }),
        None => parts.push("r reply".to_string()),
    }
    if matches!(card.agent.look, Look::Done | Look::Error) {
        parts.push("e seen".to_string());
    }
    parts.push("j/k".to_string());
    parts.push("esc".to_string());
    parts.join(" \u{b7} ")
}

fn bubble(text: String, theme: Theme, tint: Option<Hsla>, lines: usize) -> gpui_kit::Div {
    // What `rail::bubble_height` counted: the padding, and the lines.
    div()
        .w_full()
        .flex_none()
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(14.0))
        .border_1()
        .border_color(tint.map_or(transparent_black(), |tint| tint.opacity(0.45)))
        .bg(tint.map_or(theme.chip, |tint| tint.opacity(0.14)))
        .text_size(px(12.5))
        .line_height(px(LINE as f32))
        .text_color(theme.text)
        .line_clamp(lines)
        .child(SharedString::from(text))
}

fn label(text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
    div()
        .h(px(LABEL as f32))
        .text_size(px(10.5))
        .line_height(px(LABEL as f32))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.text_faint)
        .child(text.into())
}

/// What an agent's helpers (its subagents) are doing: a line for each, the
/// ones at work first.
fn helpers_of(agent: &Agent, tone: Hsla, theme: Theme) -> gpui_kit::Div {
    let at_work = agent.helpers_at_work();
    let title = match at_work {
        0 => format!("SUBAGENTS \u{b7} {} done", agent.subagents.len()),
        n => format!("SUBAGENTS \u{b7} {n} at work"),
    };
    let (shown, left) = rail::helpers_listed(agent);
    let mut block = div().flex_none().flex().flex_col().child(label(title, theme).mb(px(4.0)));
    let line = || {
        div()
            .h(px(HELPER as f32))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(7.0))
            .text_size(px(11.5))
            .line_height(px(16.0))
    };
    for (ix, sub) in shown.into_iter().enumerate() {
        let said = match (sub.done, &sub.activity, &sub.task) {
            (true, Some(last), _) => last.clone(),
            (true, None, _) => "done".to_string(),
            (false, Some(step), _) => step.clone(),
            (false, None, Some(task)) => task.clone(),
            (false, None, None) => "starting".to_string(),
        };
        let mark = if sub.done {
            glyph(assets::CHECK, crate::controls::ICON, theme.text_faint).into_any_element()
        } else {
            div()
                .size(px(12.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(div().size(px(7.0)).rounded_full().bg(tone))
                .into_any_element()
        };
        block = block.child(
            line()
                .id(("helper", ix))
                .child(mark)
                .child(
                    div()
                        .flex_none()
                        .max_w(px(118.0))
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if sub.done { theme.text_dim } else { theme.text })
                        .child(SharedString::from(sub.name.clone())),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(if sub.done { theme.text_faint } else { theme.text_dim })
                        .child(SharedString::from(said)),
                ),
        );
    }
    if left > 0 {
        block = block.child(
            line()
                .pl(px(19.0))
                .text_color(theme.text_faint)
                .child(SharedString::from(format!("+{left} more"))),
        );
    }
    block
}

fn action(id: &'static str, icon: &'static str, text: &'static str, theme: Theme) -> Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .h(px(FOOTER as f32))
        .px(px(11.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.0))
        .rounded_full()
        .bg(theme.chip)
        .border_1()
        .border_color(theme.card_border)
        .cursor_pointer()
        .hover(|style| style.bg(theme.pill_hover))
        .active(|style| style.bg(theme.pill_active))
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.text_dim)
        .child(glyph(icon, crate::controls::ICON, theme.text_dim))
        .child(text)
}

/// The note on a card that says why Cursio does not know how the agent is, and
/// when a click puts that right, the button for it.
fn silence_note(silence: Silence, key: &Key, theme: Theme, pill: &Entity<RailState>) -> gpui_kit::Div {
    let which = silence.agent().title();
    let (line, hint) = match silence {
        Silence::SetUp(agent) => (
            format!("Cursio can\u{2019}t see how {which} is"),
            if agent.tells_when_it_asks() {
                "Set it up, and it says when it works, asks or is done".to_string()
            } else {
                // Nothing it can run says that it asks: that stays a guess from its screen.
                "Set it up, and it says when it works or is done; a question is read off its screen".to_string()
            },
        ),
        Silence::Restart(_) => (
            format!("{which} is set up, but this one began before"),
            "Start it again, and it says how it is, and shows its subagents".to_string(),
        ),
    };
    let button = matches!(silence, Silence::SetUp(_)).then(|| {
        let (pill, key) = (pill.clone(), key.clone());
        div()
            .id("rail-set-up")
            .h(px(26.0))
            .px(px(12.0))
            .flex_none()
            .flex()
            .items_center()
            .rounded_full()
            .bg(theme.accent)
            .text_size(px(12.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.on_fill)
            .cursor_pointer()
            .hover(|style| style.opacity(0.85))
            .active(|style| style.opacity(0.7))
            .child("Set up")
            .on_click(move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::SetUp(key.clone()), cx))
    });
    div()
        .h(px(rail::SILENCE as f32))
        .flex_none()
        .px(px(12.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(theme.warn.opacity(0.35))
        .bg(theme.warn.opacity(0.10))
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
/// its time, when it resets, and an optional quiet session cost badge (`$0.04`).
fn limits_block(
    said: Option<&crate::limits::Said>,
    cost: Option<&str>,
    mono: SharedString,
    theme: Theme,
) -> gpui_kit::Div {
    let gauge = |label: &'static str, part: &crate::limits::Part| {
        let color = limit_tone(part, &theme);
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
                    .child(div().font_weight(FontWeight::MEDIUM).text_color(theme.text_dim).child(label))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(SharedString::from(format!("{}%", part.percent))),
                    )
                    .when(part.pace == crate::limits::Pace::Over, |this| {
                        this.child(div().flex_none().size(px(5.0)).rounded_full().bg(theme.warn))
                    })
                    .child(div().flex_1())
                    .child(
                        div()
                            .truncate()
                            .text_size(px(10.5))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(part.at.clone())),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(5.0))
                    .rounded_full()
                    .bg(theme.text_faint.opacity(0.22))
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(relative(part.fill.clamp(0.0, 1.0)))
                            .rounded_full()
                            .bg(color),
                    ),
            )
    };
    let cost_badge = cost.map(|words| {
        crate::probe::named(
            div()
                .h(px(20.0))
                .px(px(7.0))
                .flex_none()
                .flex()
                .items_center()
                .rounded_full()
                .border_1()
                .border_color(theme.card_border)
                .bg(theme.card)
                .font_family(mono)
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_dim)
                .child(SharedString::from(words.to_string())),
            || "rail-card-cost".into(),
        )
    });
    div()
        .h(px(rail::LIMITS as f32))
        .w_full()
        .flex_none()
        .px(px(10.0))
        .py(px(6.0))
        .flex()
        .items_center()
        .gap(px(12.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(theme.card_border)
        .bg(theme.chip)
        .when(said.is_some_and(|s| s.old.is_some()), |this| this.opacity(0.75))
        .children(said.and_then(|s| s.five.as_ref()).map(|part| gauge("5h", part)))
        .children(said.and_then(|s| s.week.as_ref()).map(|part| gauge("7d", part)))
        .when(said.is_none(), |this| {
            this.child(
                div()
                    .flex_1()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text_dim)
                    .child("Session cost"),
            )
        })
        .children(cost_badge)
}

/// The small pointer tab on the side of the card that faces the rail, level with the circle the card opened from.
fn card_beak(side: Side, theme: Theme) -> gpui_kit::Div {
    let beak = div()
        .absolute()
        .top(relative(0.5))
        .mt(px(-8.0))
        .w(px(6.0))
        .h(px(16.0))
        .rounded_full()
        .border_1()
        .border_color(theme.card_border)
        .bg(theme.card);
    match side {
        Side::Left => beak.left(px(PAD as f32 - 3.0)),
        Side::Right => beak.right(px(PAD as f32 - 3.0)),
    }
}

impl Render for CardView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let theme = state.theme;
        let side = state.side;
        let mono = state.mono.clone();
        let Some(card) = state.card.clone() else {
            return div().size_full().into_any_element();
        };
        // The runs of the schedules are no agent: their card is a list.
        if card.agent.key.1 == crate::runs_inbox::ENTRY {
            return self.runs_card(&card, cx);
        }
        let agent = card.agent.clone();
        let key = agent.key.clone();
        let tone = tone(agent.look, &theme);
        let has_text = !self.field.read(cx).text().trim().is_empty();
        let pill = self.state.clone();

        let sub = {
            let mut parts: Vec<String> = Vec::new();
            if let Some(machine) = agent.machine() {
                parts.push(machine.to_string());
            }
            if let Some(place) = &agent.place {
                parts.push(place.clone());
            }
            // A seat is what it is called; what it is goes in the line under.
            if agent.seat.is_some() {
                parts.push(agent.name.clone());
            }
            if agent.look != Look::Idle || agent.for_secs >= 60 {
                parts.push(rail::brief(agent.for_secs));
            }
            if agent.guessed {
                parts.push("from its screen".to_string());
            }
            parts.join(" \u{b7} ")
        };

        let header = div()
            .h(px(HEADER as f32))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(badge(&agent, tone, theme))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(15.0))
                            .line_height(px(20.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(SharedString::from(agent.title().to_string())),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.5))
                            .line_height(px(16.0))
                            .text_color(theme.text_dim)
                            .child(SharedString::from(sub)),
                    ),
            )
            .child(
                div()
                    .h(px(22.0))
                    .px(px(9.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .rounded_full()
                    .bg(tone.opacity(0.16))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tone)
                    .child(div().size(px(6.0)).rounded_full().bg(tone))
                    .child(agent.word()),
            )
            .child({
                let pinned = agent.is_pinned();
                let pill = pill.clone();
                let key = key.clone();
                crate::probe::named(
                    div()
                        .id("rail-card-pin")
                        .h(px(22.0))
                        .px(px(7.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .rounded_full()
                        .border_1()
                        .border_color(if pinned { theme.accent } else { theme.card_border })
                        .bg(if pinned { theme.accent.opacity(0.18) } else { theme.chip })
                        .text_size(px(10.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if pinned { theme.accent } else { theme.text_dim })
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.pill_hover))
                        .active(|style| style.bg(theme.pill_active))
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                            pill.update(cx, |state, cx| {
                                state.toggle_pin(&key);
                                cx.emit(RailEvent::Step(0));
                                cx.notify();
                            });
                            cx.notify();
                        }))
                        .child(glyph(assets::PIN, 11.0, if pinned { theme.accent } else { theme.text_dim }))
                        .child(if pinned { "Pinned" } else { "Pin" }),
                    || "rail-card-pin".into(),
                )
            })
            .child({
                let muted = agent.is_muted();
                let pill = pill.clone();
                let key = key.clone();
                crate::probe::named(
                    div()
                        .id("rail-card-mute")
                        .h(px(22.0))
                        .px(px(7.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .rounded_full()
                        .border_1()
                        .border_color(if muted { theme.warn } else { theme.card_border })
                        .bg(if muted { theme.warn.opacity(0.18) } else { theme.chip })
                        .text_size(px(10.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if muted { theme.warn } else { theme.text_dim })
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.pill_hover))
                        .active(|style| style.bg(theme.pill_active))
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                            pill.update(cx, |state, cx| {
                                state.toggle_mute(&key);
                                cx.emit(RailEvent::Step(0));
                                cx.notify();
                            });
                            cx.notify();
                        }))
                        .child(if muted { "Muted" } else { "Mute" }),
                    || "rail-card-mute".into(),
                )
            })
            .child(round_button("rail-card-close", assets::CLOSE, theme, 24.0).on_click({
                let pill = pill.clone();
                move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Close, cx)
            }));

        let said = agent.message.clone().filter(|_| agent.look != Look::Working);
        // What it said of the question it asks is the question: it is shown once, over the answers.
        let said = said.filter(|said| match card.menu.as_ref().and_then(|menu| menu.question.as_deref()) {
            Some(question) => !crate::menu::says_the_question(said, question),
            None => true,
        });
        let mut body = div()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(rail::BLOCK as f32));
        // What is used of the limits of this agent, when it has told, or its session cost badge alongside it.
        let said_limits = crate::limits::said_for(&agent.name);
        let cost_words = agent.cost_words();
        if said_limits.is_some() || cost_words.is_some() {
            body = body.child(limits_block(said_limits.as_ref(), cost_words.as_deref(), mono.clone(), theme));
        }
        let reply_snippet = {
            let lines = agent.last_reply_lines();
            if !lines.is_empty() {
                lines
            } else if card.menu.is_some() && !card.tail.is_empty() {
                rail::last_reply_snippet(&card.tail.join("\n"))
            } else {
                Vec::new()
            }
        };
        if !reply_snippet.is_empty() {
            body = body.child(crate::probe::named(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(label("LAST REPLY", theme))
                    .child(
                        div()
                            .w_full()
                            .px(px(10.0))
                            .py(px(6.0))
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .rounded(px(10.0))
                            .border_1()
                            .border_color(theme.card_border)
                            .bg(theme.chip)
                            .text_size(px(11.5))
                            .line_height(px(16.0))
                            .text_color(theme.text)
                            .children(reply_snippet.into_iter().map(|line| {
                                div().truncate().child(SharedString::from(line))
                            })),
                    ),
                || "rail-card-last-reply".into(),
            ));
        }
        if let Some(silence) = agent.silence {
            body = body.child(silence_note(silence, &key, theme, &pill));
        }
        if let Some(task) = &agent.task {
            body = body.child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(label("ASKED", theme))
                    .child(bubble(task.clone(), theme, None, 3)),
            );
        }
        if let Some(said) = said {
            body = body.child(bubble(said, theme, Some(tone), 3));
        }
        if let Some(activity) = &agent.activity {
            body = body.child(
                div()
                    .h(px(ACTIVITY as f32))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .child(glyph(assets::ZAP, crate::controls::ICON, theme.text_faint))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.5))
                            .line_height(px(16.0))
                            .text_color(theme.text_dim)
                            .child(SharedString::from(activity.clone())),
                    ),
            );
        }
        if !agent.subagents.is_empty() {
            body = body.child(helpers_of(&agent, tone, theme));
        }
        match &card.menu {
            Some(menu) => {
                if let Some(question) = &menu.question {
                    body = body.child(
                        div()
                            .flex_none()
                            .text_size(px(12.5))
                            .line_height(px(LINE as f32))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .line_clamp(2)
                            .child(SharedString::from(question.clone())),
                    );
                }
                // What is being held for this agent: the choice that was made is
                // shown made, and the others step back.
                let held_here = card.pending.as_ref().filter(|held| held.key == key).map(|held| held.option);
                let options = menu.options.iter().enumerate().map(|(ix, option)| {
                    let cursor = menu.cursor == Some(ix);
                    // A row that ticks something shows a box, ticked or not, and says what it is for.
                    let (ticked, option) = match crate::menu::tick(option) {
                        Some((on, rest)) => (Some(on), rest.to_string()),
                        None => (None, option.clone()),
                    };
                    let chosen = held_here == Some(ix);
                    let stepped_back = held_here.is_some() && !chosen;
                    let pill = pill.clone();
                    let key = key.clone();
                    div()
                        .id(("option", ix))
                        .h(px(OPTION as f32))
                        .px(px(10.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .rounded(px(12.0))
                        .border_1()
                        .border_color(if chosen {
                            tone
                        } else if cursor {
                            tone.opacity(0.8)
                        } else {
                            theme.card_border
                        })
                        .bg(if chosen { tone.opacity(0.18) } else { theme.chip })
                        .when(stepped_back, |this| this.opacity(0.45))
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.pill_hover))
                        .active(|style| style.bg(theme.pill_active))
                        .on_click(move |_: &ClickEvent, _, cx| {
                            emit(&pill, RailEvent::Answer(key.clone(), ix), cx)
                        })
                        .child(
                            div()
                                .size(px(20.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(if chosen { tone } else { tone.opacity(0.2) })
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if chosen { white() } else { tone })
                                .child(SharedString::from(match menu.kind {
                                    MenuKind::YesNo => if ix == 0 { "y" } else { "n" }.to_string(),
                                    _ => (ix + 1).to_string(),
                                })),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(12.5))
                                .text_color(theme.text)
                                .child(SharedString::from(option)),
                        )
                        .children(ticked.map(|on| {
                            div()
                                .size(px(16.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(5.0))
                                .border_1()
                                .border_color(if on { tone } else { theme.text_faint })
                                .when(on, |this| this.bg(tone).child(glyph(assets::CHECK, crate::controls::ICON_SMALL, white())))
                        }))
                });
                body = body.child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap(px(OPTION_GAP as f32))
                        .children(options),
                );
            }
            None if !card.tail.is_empty() => {
                body = body.child(
                    div()
                        .w_full()
                        .h(px((TAIL_PAD + TAIL_LINE * card.tail.len() as f64) as f32))
                        .flex_none()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .justify_end()
                        .px(px(10.0))
                        .py(px((TAIL_PAD / 2.0) as f32))
                        .rounded(px(12.0))
                        .bg(theme.chip)
                        .font_family(mono)
                        .text_size(px(11.0))
                        .line_height(px(TAIL_LINE as f32))
                        .text_color(theme.text_dim)
                        .children(card.tail.iter().map(|line| {
                            div()
                                .h(px(TAIL_LINE as f32))
                                .flex_none()
                                .truncate()
                                .child(SharedString::from(line.clone()))
                        })),
                );
            }
            None => {}
        }
        // The other asks that wait for the user, in the order of the queue: a line each, and a click opens its card.
        if !card.stack.others.is_empty() {
            let shown = card.stack.others.len().min(rail::STACK_SHOWN);
            let left = card.stack.others.len() - shown;
            let title = match card.stack.place {
                Some((nth, of)) => format!("WAITING FOR YOU \u{b7} {nth} of {of}"),
                None => format!("WAITING FOR YOU \u{b7} {}", card.stack.others.len()),
            };
            let mut block = div().flex_none().flex().flex_col().child(label(title, theme).mb(px(4.0)));
            for (ix, row) in card.stack.others.iter().take(shown).enumerate() {
                use crate::waiting::Kind as Asks;
                let dot = match row.kind {
                    Asks::Permission => theme.warn,
                    Asks::Question | Asks::Plan => theme.accent,
                    Asks::SignIn => theme.text_faint,
                };
                let (pill, to) = (pill.clone(), row.key.clone());
                block = block.child(
                    div()
                        .id(("queued", ix))
                        .h(px(rail::STACK_ROW as f32))
                        .flex_none()
                        .px(px(8.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .rounded(px(8.0))
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.pill_hover))
                        .on_click(move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Pick(to.clone()), cx))
                        .child(div().size(px(7.0)).flex_none().rounded_full().bg(dot))
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(row.kind.word()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .max_w(px(120.0))
                                .truncate()
                                .text_size(px(11.5))
                                .text_color(theme.text_dim)
                                .child(SharedString::from(row.who.clone())),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.5))
                                .text_color(theme.text_faint)
                                .child(SharedString::from(row.title.clone())),
                        ),
                );
            }
            if left > 0 {
                block = block.child(
                    div()
                        .h(px(rail::STACK_ROW as f32))
                        .pl(px(23.0))
                        .flex()
                        .items_center()
                        .text_size(px(11.5))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(format!("+{left} more"))),
                );
            }
            body = body.child(block);
        }

        let reply = div()
            .h(px(REPLY as f32))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.0))
            .pl(px(14.0))
            .pr(px(5.0))
            .rounded_full()
            .border_1()
            .border_color(theme.card_border)
            .bg(theme.chip)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.take_keyboard(true, window, cx)))
            .child(div().flex_1().min_w_0().child(self.field.clone()))
            .child(
                div()
                    .id("rail-send")
                    .size(px(28.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(if has_text { theme.accent } else { theme.pill_hover })
                    .when(has_text, |this| this.cursor_pointer())
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.send(window, cx)))
                    .child(glyph(assets::SEND, 14.0, if has_text { theme.on_fill } else { theme.text_faint })),
            );

        let working = agent.look == Look::Working;
        let over = matches!(agent.look, Look::Done | Look::Error);
        // An agent outside Cursio has no pane: there is nothing to open, to stop or to answer. It can be gone back to
        // in a tab here, when it said which session it is in, and sent away.
        let outside_footer = agent.outside.as_ref().map(|outside| {
            div()
                .h(px(FOOTER as f32))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.0))
                .when(outside.resume.is_some(), |this| {
                    this.child(action("rail-continue", assets::OPEN, "Continue here", theme).on_click({
                        let (pill, key) = (pill.clone(), key.clone());
                        move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Continue(key.clone()), cx)
                    }))
                })
                .child(action("rail-forget", assets::CHECK, "Dismiss", theme).on_click({
                    let (pill, key) = (pill.clone(), key.clone());
                    move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Forget(key.clone()), cx)
                }))
                .child(div().flex_1())
        });
        // The entry of a computer that cannot be reached has no pane either: it can be asked again, and the computer
        // can be opened (which says why in its own words, and tries to connect).
        let gone_footer = agent.gone.as_ref().map(|_| {
            div()
                .h(px(FOOTER as f32))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(action("rail-retry", assets::OPEN, "Try again", theme).on_click({
                    let (pill, key) = (pill.clone(), key.clone());
                    move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Retry(key.clone()), cx)
                }))
                .child(action("rail-open", assets::OPEN, "Open computer", theme).on_click({
                    let (pill, key) = (pill.clone(), key.clone());
                    move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Reveal(key.clone()), cx)
                }))
                .child(div().flex_1())
        });
        let outside_footer = outside_footer.or(gone_footer);
        let footer = match &card.pending {
            // An answer said to another computer is on its way, and cannot be taken back: it says so, and when it did
            // not get there it says why, with a way to put the words away.
            Some(held) if !held.is_held() => {
                let failed = matches!(held.stage, rail::Stage::Failed(_) | rail::Stage::Kept(_));
                let kept = matches!(held.stage, rail::Stage::Kept(_));
                div()
                    .h(px(FOOTER as f32))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .when(failed, |this| {
                        // A kept answer is taken back (it is not sent when the computer answers); a note of one that was refused is put away.
                        let (icon, words) = if kept { (assets::UNDO, "Take it back") } else { (assets::CHECK, "Dismiss") };
                        this.child(action("rail-undo", icon, words, theme).on_click({
                            let pill = pill.clone();
                            move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Undo, cx)
                        }))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .max_h(px(FOOTER as f32))
                            .line_clamp(2)
                            .text_size(px(11.0))
                            .line_height(px(14.0))
                            .text_color(if failed { theme.warn } else { theme.text_dim })
                            .child(SharedString::from(held.words(held.key == key))),
                    )
            }
            // An answer is on its way, and can be taken back until it goes.
            Some(held) => div()
                .h(px(FOOTER as f32))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(action("rail-undo", assets::UNDO, "Take it back", theme).on_click({
                    let pill = pill.clone();
                    move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Undo, cx)
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.0))
                                .line_height(px(14.0))
                                .text_color(theme.text_dim)
                                .child(SharedString::from(held.words(held.key == key))),
                        )
                        .child(
                            div().w_full().h(px(3.0)).rounded_full().bg(theme.pill_hover).child(
                                div().h_full().rounded_full().bg(tone).with_animation(
                                    ("hold", held.serial),
                                    Animation::new(Duration::from_secs_f32(held.hold.max(0.1))),
                                    |bar, delta| bar.w(relative(1.0 - delta)),
                                ),
                            ),
                        ),
                )
                .child(div().text_size(px(10.5)).text_color(theme.text_faint).child("esc")),
            None => div()
                .h(px(FOOTER as f32))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(action("rail-open", assets::OPEN, "Open in Cursio", theme).on_click({
                    let (pill, key) = (pill.clone(), key.clone());
                    move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Reveal(key.clone()), cx)
                }))
                .when(working || agent.look == Look::Waiting, |this| {
                    this.child(action("rail-stop", assets::STOP, "Stop", theme).on_click({
                        let (pill, key) = (pill.clone(), key.clone());
                        move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Interrupt(key.clone()), cx)
                    }))
                })
                .when(over, |this| {
                    this.child(action("rail-seen", assets::CHECK, "Seen", theme).on_click({
                        let (pill, key) = (pill.clone(), key.clone());
                        move |_: &ClickEvent, _, cx| emit(&pill, RailEvent::Clear(key.clone()), cx)
                    }))
                })
                .child(div().flex_1())
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(hint_of(&card))),
                ),
        };

        div()
            .relative()
            .size_full()
            .p(px(PAD as f32))
            .key_context("RailCard")
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::on_key))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter" {
                    cx.stop_propagation();
                    this.send(window, cx);
                }
            }))
            .child(card_beak(side, theme))
            .child(
                div()
                    .relative()
                    .size_full()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .gap(px(SECTION as f32))
                    .p(px(INSET as f32))
                    .rounded(px(RADIUS as f32))
                    .border_1()
                    .border_color(theme.card_border)
                    .bg(theme.card)
                    .text_color(theme.text)
                    .when(agent.look != Look::Idle, |this| this.child(wash(tone, theme)))
                    .child(header)
                    .child(body)
                    .when(outside_footer.is_none(), |this| this.child(reply))
                    .child(match outside_footer {
                        Some(outside_footer) => outside_footer,
                        None => footer,
                    }),
            )
            .into_any_element()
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

/// How far a panel comes from when it appears.
const SLIDE: f64 = 26.0;

/// The shell's part of the rail.
pub struct Host {
    pub state: Entity<RailState>,
    pill: Option<Panel>,
    card: Option<Panel>,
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
    /// A test: windows open only where there is no real screen to put them on.
    panels_allowed: bool,
    scripted: bool,
    dark: bool,
}

/// The shapes of the pill's glass, for `n` agents: one capsule, as the circles are in.
pub fn pill_shapes(n: usize) -> Vec<Shape> {
    vec![Shape { x: PAD, y: PAD, w: PILL_WIDTH, h: rail::pill_height(n), radius: PILL_WIDTH / 2.0 }]
}

/// The shapes of the glass of the notch the pill shrinks to, for `n` agents.
/// There are as many as the pill has (one), so that when the rail grows and
/// shrinks the glass runs from the one to the other.
pub fn notch_shapes(side: Side, n: usize) -> Vec<Shape> {
    let (x, y) = rail::notch_glass(side);
    // A capsule of which the half at the edge is outside the window, which is
    // the end of the screen: it is flat there, and round where it faces in.
    let r = rail::NOTCH / 2.0;
    vec![Shape { x, y, w: rail::NOTCH + r, h: rail::notch_height(n), radius: r }]
}

/// The shape of the card's glass, in a window of this size.
pub fn card_shapes(size: (f64, f64)) -> Vec<Shape> {
    vec![Shape { x: PAD, y: PAD, w: size.0 - 2.0 * PAD, h: size.1 - 2.0 * PAD, radius: RADIUS }]
}

/// Where the rail's pieces are for the given agents and card, `at` along the
/// edge: the pill's look (or the notch's, when `tucked`) and, when a card is
/// open, the card's.
pub fn looks(
    area: Frame,
    side: Side,
    at: f64,
    agents: &[Agent],
    card: Option<&Card>,
    tucked: bool,
) -> (PanelLook, Option<PanelLook>) {
    if tucked {
        let notch =
            PanelLook { frame: rail::notch_frame(area, side, agents.len(), at), shapes: notch_shapes(side, agents.len()) };
        return (notch, None);
    }
    let size = rail::rail_size(agents.len());
    let frame = rail::rail_frame(area, size, side, at);
    let pill = PanelLook { frame, shapes: pill_shapes(agents.len()) };
    let card = card.map(|card| {
        let at = agents
            .iter()
            .position(|agent| agent.key == card.agent.key)
            .map_or(0, |at| at.min(rail::seats(agents.len()).0.saturating_sub(1)));
        let size = (CARD_WIDTH, rail::card_height(card));
        let frame = rail::card_frame(area, frame, size, side, rail::dot_level(frame, at));
        PanelLook { frame, shapes: card_shapes((frame.w, frame.h)) }
    });
    (pill, card)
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
        let state = cx.new(|_| RailState { theme, mono, agents: Vec::new(), card: None, side, tucked: false });
        Host {
            state,
            pill: None,
            card: None,
            show,
            side,
            at: rail::MIDDLE,
            dismissed: Dismissal::none(),
            forced: false,
            hovered: false,
            tucked: false,
            // A scripted run on a real screen must not put windows on it; one
            // that has no screen (the offscreen build) may.
            panels_allowed: !scripted || cfg!(feature = "offscreen") || std::env::var_os("CURSIO_RAIL_PANELS").is_some(),
            scripted,
            dark: theme.appearance == crate::theme::Appearance::Dark,
        }
    }

    pub fn dismiss(&mut self, urgent: usize) {
        self.dismissed = Dismissal::at(urgent);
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

    /// Whether the pointer is to be looked for: the notch that the rail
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
        rail::on_the_rail(panel.target.frame, self.tucked, self.side, at)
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
        let dark = theme.appearance == crate::theme::Appearance::Dark;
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
        for panel in [&self.pill, &self.card].into_iter().flatten() {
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
        for panel in [&self.pill, &self.card].into_iter().flatten() {
            if let Some(native) = &panel.native {
                native.apply_plan();
            }
        }
    }

    /// What the system has of the rail's windows that are open, for `cursio rail status`.
    pub fn panel_facts(&self) -> Vec<crate::railstatus::PanelFacts> {
        [("pill", &self.pill), ("card", &self.card)]
            .into_iter()
            .filter_map(|(which, panel)| panel.as_ref()?.native.as_ref()?.facts(which))
            .collect()
    }

    /// Whether the rail is to be on the screen, given how things are.
    pub fn wanted(&mut self, agents: &[Agent], window_in_front: bool) -> bool {
        // The limits of the agents are read only while Cursio is the app in front (see `limits`), which is said here.
        crate::limits::set_front(window_in_front);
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
        let tucked = rail::tucked(
            self.show,
            &Tally::of(&agents),
            card.is_some(),
            self.forced,
            self.hovered,
        );
        self.state.update(cx, |state, cx| {
            if state.agents != agents || state.card != card || state.side != side || state.tucked != tucked {
                state.agents = agents.clone();
                state.card = card.clone();
                state.side = side;
                state.tucked = tucked;
                cx.notify();
            }
        });
        self.tucked = tucked;
        if !wanted || !self.panels_allowed {
            self.close(true, cx);
            self.close_card(true, cx);
            return;
        }
        let (area, ceiling) = panel::area(self.scripted);
        let (pill, card_look) = looks(area, self.side, self.at, &agents, card.as_ref(), tucked);
        self.place_pill(pill, ceiling, cx);
        match card_look {
            Some(look) => self.place_card(look, ceiling, cx),
            None => self.close_card(true, cx),
        }
    }

    /// Opens a window that does not take the keyboard: the card is for
    /// whoever has it to look at, and takes it only when the reply is clicked.
    fn open<V: Render>(
        &mut self,
        start: &PanelLook,
        ceiling: f64,
        cx: &mut Context<Shell>,
        build: impl FnOnce(Entity<RailState>, &mut Window, &mut App) -> Entity<V>,
    ) -> Option<Panel> {
        let state = self.state.clone();
        let natives: Rc<RefCell<Option<Native>>> = Rc::new(RefCell::new(None));
        let options = panel::options(start.frame, ceiling, false);
        let made = {
            let natives = natives.clone();
            panel::open(options, &start.shapes, self.dark, cx, move |window, cx| {
                if let Some(native) = Native::of(window) {
                    // Nothing of it shows until it is in place.
                    native.fade(0.0);
                    *natives.borrow_mut() = Some(native);
                }
                build(state, window, cx)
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
                    at: Rc::new(RefCell::new(start.clone())),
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
    /// place.
    fn look_at_edge(&self, look: &PanelLook, toward: Side) -> PanelLook {
        let push = match toward {
            Side::Right => SLIDE,
            Side::Left => -SLIDE,
        };
        PanelLook { frame: Frame { x: look.frame.x + push, ..look.frame }, shapes: look.shapes.clone() }
    }

    /// A window that cannot be moved by the system (a test has none) is
    /// opened again when what it shows needs another size.
    fn outgrown(panel: &Option<Panel>, look: &PanelLook) -> bool {
        panel.as_ref().is_some_and(|panel| {
            let at = panel.at.borrow();
            panel.native.is_none() && (at.frame.w != look.frame.w || at.frame.h != look.frame.h)
        })
    }

    fn place_pill(&mut self, look: PanelLook, ceiling: f64, cx: &mut Context<Shell>) {
        if Self::outgrown(&self.pill, &look) {
            self.close(false, cx);
        }
        if self.pill.is_none() {
            let start = self.look_at_edge(&look, self.side);
            self.pill = self.open(&start, ceiling, cx, |state, _, cx| {
                cx.new(|cx| Pill::new(state, cx))
            });
            let Some(panel) = &mut self.pill else {
                return;
            };
            Self::glide(panel, look, cx);
            return;
        }
        if let Some(panel) = &mut self.pill {
            Self::glide(panel, look, cx);
        }
    }

    /// Puts the rail at once where a hand takes it, along the edge or to the
    /// other edge, with no gliding: it goes as the hand does, and the card, if
    /// there is one, goes with it.
    pub fn follow(&mut self, at: f64, side: Side, cx: &mut Context<Shell>) {
        self.at = at.clamp(0.0, 1.0);
        self.side = side;
        let (agents, card) = {
            let state = self.state.read(cx);
            (state.agents.clone(), state.card.clone())
        };
        self.state.update(cx, |state, cx| {
            if state.side != side {
                state.side = side;
                cx.notify();
            }
        });
        let (area, _) = panel::area(self.scripted);
        let (pill, card_look) = looks(area, side, self.at, &agents, card.as_ref(), self.tucked);
        Self::put(&mut self.pill, pill);
        if let Some(look) = card_look {
            Self::put(&mut self.card, look);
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

    fn place_card(&mut self, look: PanelLook, ceiling: f64, cx: &mut Context<Shell>) {
        if Self::outgrown(&self.card, &look) {
            self.close_card(false, cx);
        }
        if self.card.is_none() {
            // It comes out of the rail: from a little nearer to it.
            let start = self.look_at_edge(&look, self.side);
            self.card = self.open(&start, ceiling, cx, |state, window, cx| {
                cx.new(|cx| CardView::new(state, window, cx))
            });
            let Some(panel) = &mut self.card else {
                return;
            };
            Self::glide(panel, look, cx);
            return;
        }
        if let Some(panel) = &mut self.card {
            Self::glide(panel, look, cx);
        }
    }

    /// Brings a panel to where it is to be, with the window moved by the
    /// system between two updates of the app. A panel that is asked to go
    /// where it is already going is left to get there; one that is not yet
    /// fully there fades in on the way.
    fn glide(panel: &mut Panel, to: PanelLook, cx: &mut Context<Shell>) {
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
        let steps = panel::glide(&from, &to, STEPS);
        let (at, alpha) = (panel.at.clone(), panel.alpha.clone());
        let started = alpha.get();
        panel.motion = Some(cx.spawn(async move |_, cx| {
            let count = steps.len();
            for (ix, look) in steps.into_iter().enumerate() {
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
            Some(native) if animated => {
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
        let toward = Some(self.side);
        Self::take(self.pill.take(), cx, animated, toward);
    }

    pub fn close_card(&mut self, animated: bool, cx: &mut Context<Shell>) {
        let toward = Some(self.side);
        Self::take(self.card.take(), cx, animated, toward);
    }

    /// The window handles, for a screenshot in a test.
    pub fn pill_handle(&self) -> Option<AnyWindowHandle> {
        self.pill.as_ref().map(|panel| panel.handle)
    }

    pub fn card_handle(&self) -> Option<AnyWindowHandle> {
        self.card.as_ref().map(|panel| panel.handle)
    }

    /// The card's view, for a test to type into.
    pub fn card_view(&self) -> Option<Entity<CardView>> {
        self.card.as_ref()?.view.clone().downcast::<CardView>().ok()
    }

    /// The numbers the system knows the windows by.
    #[cfg(not(feature = "offscreen"))]
    pub fn pill_number(&self) -> Option<u32> {
        self.pill.as_ref()?.native.as_ref()?.number()
    }

    #[cfg(not(feature = "offscreen"))]
    pub fn card_number(&self) -> Option<u32> {
        self.card.as_ref()?.native.as_ref()?.number()
    }

    /// Where the pill is, or is going.
    pub fn pill_frame(&self) -> Option<Frame> {
        self.pill.as_ref().map(|panel| panel.at.borrow().frame)
    }

    pub fn card_frame(&self) -> Option<Frame> {
        self.card.as_ref().map(|panel| panel.at.borrow().frame)
    }
}

pub(super) fn card_can_clear(card: &Card) -> bool {
    if card.agent.key.1 == crate::runs_inbox::ENTRY {
        card.runs.iter().any(crate::runs_inbox::Row::can_be_read)
    } else {
        matches!(card.agent.look, Look::Done | Look::Error)
    }
}

fn card_enter_reveals(key: &rail::Key, has_text: bool) -> bool {
    key.1 == crate::runs_inbox::ENTRY || !has_text
}

#[cfg(test)]
mod tests {
    use super::*;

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
            gone: None,
        }
    }

    fn screen() -> Frame {
        Frame { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 }
    }

    #[test]
    fn the_pills_glass_is_one_capsule_that_fills_its_window_but_for_the_margins() {
        for n in [0, 1, 3, 5, 8, 30] {
            let agents: Vec<Agent> = (0..n).map(|ix| agent(ix as u32, Look::Working)).collect();
            let (pill, card) = looks(screen(), Side::Right, rail::MIDDLE, &agents, None, false);
            assert!(card.is_none());
            let [glass] = pill.shapes[..] else { panic!("{n}: {:?}", pill.shapes) };
            // Nothing is above it: the window is its height and the margin on either side.
            assert_eq!((glass.x, glass.y), (PAD, PAD), "{n}");
            assert_eq!((glass.w, glass.h), (PILL_WIDTH, rail::pill_height(n)), "{n}");
            assert_eq!((pill.frame.w, pill.frame.h), (glass.w + 2.0 * PAD, glass.h + 2.0 * PAD), "{n}");
            assert_eq!(glass.radius, PILL_WIDTH / 2.0, "{n}");
        }
    }

    #[test]
    fn the_glass_runs_from_the_pill_to_the_notch_and_back_shape_to_shape() {
        let agents = [agent(1, Look::Working), agent(2, Look::Waiting), agent(3, Look::Idle)];
        for side in [Side::Left, Side::Right] {
            let (pill, _) = looks(screen(), side, rail::MIDDLE, &agents, None, false);
            let (notch, _) = looks(screen(), side, rail::MIDDLE, &agents, None, true);
            assert_eq!(pill.shapes.len(), notch.shapes.len(), "{side:?}");
            // Level with each other in the middle of the edge, so that the glass shrinks towards the middle.
            assert!((pill.frame.y + pill.frame.h / 2.0 - (notch.frame.y + notch.frame.h / 2.0)).abs() < 0.01, "{side:?}");
        }
    }

    #[test]
    fn a_card_is_level_with_its_circle_in_the_pill_that_has_no_button_above_it() {
        let agents = [agent(1, Look::Working), agent(2, Look::Waiting)];
        let asked = Card { agent: agents[1].clone(), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Default::default() };
        let (pill, card) = looks(screen(), Side::Right, rail::MIDDLE, &agents, Some(&asked), false);
        let card = card.expect("the card of an agent that is in the pill");
        let centre = pill.frame.y + pill.frame.h - (PAD + PILL_PAD + DOT + DOT_GAP + DOT / 2.0);
        assert_eq!(rail::dot_level(pill.frame, 1), centre);
        // In the middle of a tall screen nothing holds the card back: its middle is on the circle's.
        assert!((card.frame.y + card.frame.h / 2.0 - centre).abs() < 1.0, "{:?} {centre}", card.frame);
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

    #[gpui_kit::test]
    fn card_renders_pin_mute_controls_last_reply_and_cost_badge_and_toggles_via_rail_event(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt as _;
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
            crate::probe::forget();
            window.render_frame(cx);
            assert!(crate::probe::centre("rail-card-pin").is_some(), "expected rail-card-pin control");
            assert!(crate::probe::centre("rail-card-mute").is_some(), "expected rail-card-mute control");
            assert!(crate::probe::centre("rail-card-cost").is_some(), "expected rail-card-cost control");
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
}
