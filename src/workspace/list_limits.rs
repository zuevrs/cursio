//! The limits at the foot of the tab list (b2837, `research120`): ONE quiet row of what each agent that is switched on and has told its plan has left, between the rows of the tabs and the foot's buttons
//! (`limits::at_hand::TELLERS`). A piece of the row is the agent's flat mark in the middle of a thin ring that says how much of the window of its plan that presses most (`Said::pressing`) is used, and
//! nothing else: the pieces stand close together with no room kept for a figure, because the row is there for one decision, which agent has room before a task is started, and a ring says that at a glance.
//! The figure of the piece that is pointed at, or that has the keyboard, comes in the free place after the row with its period (`8% wk`: a figure with no period is not a figure: `8%` of the week and `8%` of the
//! 5 hours are not the same thing), and goes when the pointer or the key goes. A plan that is almost used up keeps its figure beside its ring whatever is pointed at (`keeps_figure`). What does not serve the
//! decision (each window with when it refills, how long ago it was told) is in the tip of the piece, in the words of a screen reader and on the card that a press opens, which asks the agent again where it can be asked.
//! Numbers that are old are drawn quietly, and stay where a question did not come back with new ones. The pieces stand side by side in ONE row, the one that presses most first, and the agents that the row has
//! no room for are behind a chip of `+N` at its end (`fit`, `limits_more`), which opens a menu of them: the strip is as tall with six agents as with one, and a piece never wraps its figure from its period.
//!
//! THE LIST DRAWS NUMBERS AND NOTHING ELSE (`limits::at_hand::listed`). An agent that has told nothing has no piece, whatever state it stands in: `Reading…`, `Not read yet`, `Press to read`, `Could not read`,
//! `Nothing used yet` and `Sign in` are said where a person works with that agent: under the field of its Thread (`chat_ui/limits_strip.rs`), on its card in Settings, and on the card that a press on a piece
//! opens, which has its own `Sign in`. So no piece comes to the list and goes again as a question is answered, a press on a piece never takes a person to another tab, and the strip is never shorter by
//! itself. One case takes a piece away: every window it told is past its reset, and the numbers are void (`limits::said_for`). An agent that has no plan to tell, or whose program is not here, has no piece.
//! It is the line under the field of a Thread for the whole list: exactly one of the two says the plan of the Thread's agent (`limits_here`), and both read what the card, the rail and the Thread
//! read (`limits::said_for`, `limits::at_hand::kind_of`), so they hold no number that the card does not. A press on a piece opens that card (`controls::limits_card::card_for`) over it.
//!
//! WHEN IT IS THERE is a rule as plain data (`plan`, `fit`, `limits::at_hand::kind`, `limits::at_hand::listed`), so that every case is tested without a window: for each agent that the window's list has (switched on,
//! here, with a card of ours) and that told numbers, never where the person turned it off (`limits_in_list`), and one piece at most for each of the six agents whose plans can be read. The strip is one row
//! (`height`) and takes nothing where it is not there, so nothing of the list moves for an agent that has no piece.
//!
//! WHAT IS LIT is one piece at a time (`lit_of`): the piece the pointer is on while the pointer was the last input, or the piece that has the keyboard where a key was, so that the fill of the pointer and the ring
//! of the key are never on two pieces and the figure that comes is the lit piece's. Its words come in the room after the row on the spring of every other change of strength (`springs::FADE`), by their opacity alone:
//! nothing moves, no piece changes its box, and where there is no room for the widest of them the words are the first line of the piece's tip instead (`room_to_reveal`). All of it is measured in each frame,
//! whatever is lit, so that pointing at a piece never changes what the row is.
//!
//! The ring and the figure of a window that is going (from three in four used, or faster than its time) are in the ink of a warning, the words' pair (`warn`), never a dot's token, and the figure in the medium weight,
//! so that it does not rest on its colour alone.

use super::sidebar::FOOT_SIDE;
use super::*;
use crate::chrome_buttons;
use crate::controls::limits_card::{self, Headline};
use crate::design::springs::{self, Glide};
use crate::design::{self, Lit, Surface, Tone};
use crate::design::{Form, Shaped};
use crate::limits::at_hand::{self, Outcome, Tells};
use crate::limits::{self, Ask, Said};
use crate::rail::Level;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

/// How tall a row of the strips under the list is, and the room kept over the first one so that a strip does not touch the last row of the list. The strips of the assistants and of the standing agents are
/// as tall as this; the quota row has its own height.
pub(super) const LINE: f32 = 22.0;
pub(super) const TOP: f32 = 4.0;
const ROW: f32 = 26.0;
const SIDE: f32 = FOOT_SIDE + design::XS;
pub(super) const PIECE: f32 = controls::ICON_BUTTON;
/// Leave eight points between visible rings. The pointer targets extend into that space.
const GAP: f32 = design::SM - (PIECE - RING_BOX);
/// The size of the words of a piece: the size of the small words of the list's rows.
pub(super) const WORDS: f32 = 11.5;
/// Centre the ring within the full pointer target.
const RING_BOX: f32 = crate::sidebar::fan::MARK;
/// The room between the last piece of the row (or the chip) and the words that a lit piece brings.
const REVEAL_GAP: f32 = design::SM;
/// What the parts of the card that a piece opens are named from: `limits-menu-head`, `limits-menu-0`, `limits-menu-refresh`.
const CARD: &str = "limits-menu";
/// What the parts of the menu of the agents that the row had no room for are named from: `limits-more-0`.
const MORE: &str = "limits-more";
/// The chip of `+N`, as the window knows it.
const MORE_CHIP: &str = "side-limits-more";
/// How wide the chip of `+N` is: two figures and a sign in the small words, and the room for a press.
const MORE_WIDTH: f32 = 26.0;

/// What the window knows of one agent that can tell its plan, as values: what `plan` is given.
#[derive(Clone, Debug)]
pub(super) struct Seen {
    pub who: &'static str,
    pub tells: Tells,
    /// What the agent told, with the windows that are over already left out (`limits::said_for`).
    pub said: Option<Said>,
    pub ask: Ask,
    /// What the last question came to (`at_hand::outcome_of`).
    pub outcome: Option<Outcome>,
    /// The window knows that the agent asks for a sign-in.
    pub signed_out: bool,
    /// The agent's program is here (`at_hand::here`).
    pub here: bool,
}

/// One piece of the strip: an agent that told numbers and the window of its plan that presses most.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line {
    pub who: &'static str,
    /// The window that presses most (`limits_card::headline`): which period it is of, how much of it is used in whole per cent as the card says it (the figure and the ring of the piece), and how the plan
    /// stands by the worst of its windows, by the rail's own levels: a ring and a figure at `Warn` or `Danger` are drawn in the ink of a warning.
    pub head: Headline,
    /// What the agent told: what resting the pointer on the piece says of each window is drawn from it (`limits_card::tip_of`).
    pub said: Said,
    /// How long ago the agent told, where that is long ago (`12m ago`, `Said::age`): the piece is drawn quietly, and the tip and the card say how long.
    pub old: Option<String>,
}

/// What the window knows of each agent of `on` (the agents of its list, with whether each asks for a sign-in: `agents_on`) that can tell its plan, in the order the tellers are listed.
pub(super) fn seen(on: &[(String, bool)]) -> Vec<Seen> {
    at_hand::TELLERS
        .iter()
        .filter_map(|teller| {
            let who = teller.product.name();
            let (_, signed_out) = on.iter().find(|(name, _)| crate::agents::same_agent(name, who))?;
            // Claude Code is never asked, and the question that is out for another agent is not its question.
            let ask = if teller.tells == Tells::OnItsOwn { Ask::Idle } else { limits::ask_state_for(who) };
            Some(Seen { who, tells: teller.tells, said: limits::said_for(who), ask, outcome: at_hand::outcome_of(who), signed_out: *signed_out, here: at_hand::here(who) })
        })
        .collect()
}

/// The rule: the pieces of the strip for what the window knows of its agents. A piece is for an agent that told numbers (`at_hand::listed`) and for no other state: the agent that presses most first, and one
/// that presses as much as another after it in the order it came in. An agent that has told nothing has no piece however it stands (a question out, a sign-in asked for, a read that failed), and neither has
/// one that has no plan to tell, whose program is not here, or that told no window.
pub(super) fn plan(seen: &[Seen]) -> Vec<Line> {
    let mut lines = Vec::new();
    for one in seen {
        let facts = at_hand::Facts { tells: one.tells, said: one.said.as_ref(), ask: &one.ask, outcome: one.outcome.as_ref(), signed_out: one.signed_out, here: one.here };
        if !at_hand::kind(&facts).is_some_and(at_hand::listed) {
            continue;
        }
        let Some(said) = one.said.as_ref() else { continue };
        // The window that presses most is the one that stops the work first, so its figure says how much room the agent has; the ink says how the plan stands by the worst of its windows (`limits_card::headline`).
        let Some(head) = limits_card::headline(said) else { continue };
        lines.push(Line { who: one.who, head, said: said.clone(), old: said.age().map(str::to_string) });
    }
    // The sort is stable, so a tie keeps the order that the agents came in.
    lines.sort_by_key(|line| std::cmp::Reverse(line.head.percent));
    lines
}

/// What the window tells a Thread of its agent `who`, from the lines that the list draws in this frame (none where the list is not there) and the agent's place among those that are on (`mine`, with whether
/// it asks for a sign-in). `in_list` is true only where the list has a line for the agent, and the line under the field stands down then; for every state that the list leaves out, the Thread says it
/// (`at_hand::Here::thread_says`).
pub(super) fn here_for(who: &str, lines: &[Line], mine: Option<&(String, bool)>) -> at_hand::Here {
    let in_list = lines.iter().any(|line| crate::agents::same_agent(line.who, who));
    at_hand::Here { in_list, signed_out: mine.is_some_and(|(_, out)| *out), on: mine.is_some() }
}

/// How tall the strip is for `rows` rows of it: nothing where there are none.
pub(super) fn height(rows: usize) -> f32 {
    rows as f32 * ROW
}

/// How many of the pieces of the strip stand in its one row, where the row has `room` points and the pieces are `widths` wide with `GAP` between them: all of them where they fit, and else as many as fit
/// with the chip of `+N` after them (`MORE_WIDTH`), which stands for the rest. Never fewer than one, so that the agent that presses most is always in the row (a piece that is wider than the whole row
/// is cut at its right end: `limits_piece`). The count is what the height of the strip and the drawing both follow, so that the strip is as tall as it was drawn.
pub(super) fn fit(widths: &[f32], room: f32) -> usize {
    let all: f32 = widths.iter().sum::<f32>() + GAP * widths.len().saturating_sub(1) as f32;
    if all <= room {
        return widths.len();
    }
    let mut used = MORE_WIDTH;
    let mut count = 0;
    for &width in widths {
        let next = used + GAP + width;
        if next > room {
            break;
        }
        used = next;
        count += 1;
    }
    count.max(1)
}

/// How wide the pieces of the row and the chip of `+N` that stands for the rest (`more`) are together, with `GAP` between them: the group that the words of a lit piece come after.
fn group_width(widths: &[f32], more: bool) -> f32 {
    widths.iter().sum::<f32>() + GAP * widths.len().saturating_sub(1) as f32 + if more { GAP + MORE_WIDTH } else { 0.0 }
}

/// Whether the place after a group `group` points wide, in a row `room` points wide, holds `most` points of words and the room that keeps them from the group (`REVEAL_GAP`). Where it does not, nothing is
/// drawn there and the words are said in the tip of the piece (`tip_title`).
pub(super) fn room_to_reveal(room: f32, group: f32, most: f32) -> bool {
    room - group - REVEAL_GAP >= most
}

/// How wide a piece is where the words of its figure measure `words` (`headline_width`): the disc of its ring and, where it keeps its figure beside the ring (`keeps`), the room before the words and after them.
/// A piece that does not is as wide as it is tall, and no room is kept for words that are not there.
fn piece_width_of(keeps: bool, words: f32) -> f32 {
    if keeps { PIECE + design::XS + words + design::SM } else { PIECE }
}

/// Which piece is lit: the one that the pointer is on while the pointer was the last input, and the one that has the keyboard where a key was (the rule of GPUI's own `focus_visible`, `controls::ring_shown`).
/// The fill of the pointer is held back while a key is the last input, so the two are never on two pieces, and the figure that comes is the lit one's.
fn lit_of<'a>(pointed: Option<&'a str>, keyed: Option<&'a str>, by_key: bool) -> Option<&'a str> {
    if by_key { keyed } else { pointed }
}

/// Whether a piece keeps its figure beside its ring whatever is lit: the plan is almost used up, from nine in ten used, which is the rail's `Danger`. It is the one state that a person who looks at the row at rest
/// must not miss. A plan that only goes (`Warn`) is told by the ink of its ring, and its figure comes with the pointer or the key.
pub(super) fn keeps_figure(line: &Line) -> bool {
    line.head.level == Level::Danger
}

/// The gauge reflects usage even when the figure shows remaining capacity.
fn ring_ink(line: &Line, theme: &Theme) -> gpui_kit::Hsla {
    if line.old.is_some() { return theme.text_faint }
    match line.head.percent {
        95.. => theme.danger,
        80.. => theme.warn,
        _ => theme.text_dim,
    }
}

/// Keep the track independent of the fill, even for an exhausted plan.
fn limit_ring(line: &Line, left: bool, theme: &Theme) -> gpui_kit::Div {
    let ink = ring_ink(line, theme);
    let share = limits_card::ring_share(line.head.percent, left) as f32 / 100.0;
    let inset = px((PIECE - RING_BOX) / 2.0);
    div().absolute().top(inset).left(inset).size(px(RING_BOX))
        .child(div().absolute().inset_0().shaped(Form::Round).border(px(2.0)).border_color(design::line(theme, Tone::Ground)))
        .child(gpui_kit::canvas(|_, _, _| (), move |bounds, (), window, _| {
            let centre = bounds.center();
            let radius = f32::from((bounds.size.width - px(2.0)) / 2.0);
            let points = crate::progress_ring::arc((centre.x.into(), centre.y.into()), radius, share);
            let mut path = gpui_kit::PathBuilder::stroke(px(2.0));
            for (i, (x, y)) in points.into_iter().enumerate() {
                let point = gpui_kit::point(crate::scale::raw(x), crate::scale::raw(y));
                if i == 0 { path.move_to(point) } else { path.line_to(point) }
            }
            if share > 0.0 && let Ok(path) = path.build() {
                window.paint_path(path, ink);
            }
        }).absolute().inset_0())
}

/// The ink of the figure that a piece says: the same as its ring where the plan is going, and the text's own where all is well (the figure of a piece that is pointed at is read, as the ink of any row that is
/// pointed at steps up to the text's); quiet where the numbers are old.
fn figure_ink(line: &Line, theme: &Theme) -> gpui_kit::Hsla {
    match line.head.level {
        _ if line.old.is_some() => theme.text_faint,
        Level::Ok => theme.text,
        Level::Warn => theme.warn,
        Level::Danger => theme.danger,
    }
}

/// The agent's mark, flat and quiet as the marks of the list are: its logo in the ink of the small words, or its letters where it has no logo. The strip of the standing agents stands its rows on it.
pub(super) fn mark_of(who: &str, theme: Theme) -> gpui_kit::AnyElement {
    limits_card::mark(who, theme.text_dim, WORDS)
}

/// What a piece that has no room in the row says in the tip of the chip and in the menu behind it: its figure and its period (`8% wk`), as the piece itself would have said them.
fn more_line(line: &Line, left: bool) -> String {
    format!("{} {}", limits_card::figure(line.head.percent, left), limits_card::tag(line.head.period))
}

/// The first line of the tip of a piece: the agent's name, and where the row has no room for the words of a lit piece (`room_to_reveal`) the figure and the period after it (`Codex \u{b7} 48% wk`), so that
/// the figure is said where it is wanted and in the one way it would have been (`more_line`).
fn tip_title(line: &Line, left: bool, reveals: bool) -> String {
    if reveals || keeps_figure(line) { line.who.to_string() } else { format!("{} \u{b7} {}", line.who, more_line(line, left)) }
}

/// How wide `text` stands on one line in the small words of the strip (in the medium weight where `medium`), in points of the design: set in the window's own text, as the rows of the list are.
fn words_width(window: &Window, text: &str, medium: bool) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let mut run = window.text_style().to_run(text.len());
    if medium {
        run.font.weight = crate::theme::medium();
    }
    let line = window.text_system().shape_line(SharedString::from(text.to_string()), crate::scale::px(WORDS), &[run], None);
    crate::scale::design(f32::from(line.width))
}

/// How wide the words of a piece's figure stand, as `limits_card::headline_words` sets them: the figure, the room, and the period.
fn headline_width(line: &Line, left: bool, window: &Window) -> f32 {
    let figure = words_width(window, &limits_card::figure(line.head.percent, left), line.head.level != Level::Ok);
    figure + design::XS + words_width(window, limits_card::tag(line.head.period), false)
}

/// How wide a piece stands as `limits_piece` draws it (`piece_width_of`).
fn piece_width(line: &Line, left: bool, window: &Window) -> f32 {
    let keeps = keeps_figure(line);
    piece_width_of(keeps, if keeps { headline_width(line, left, window) } else { 0.0 })
}

/// What the strip keeps from one frame to the next, as a state of the window (`Window::use_keyed_state`): the piece that the pointer is on, the stop of the Tab key that each piece is, and how much of each
/// piece's words shows.
#[derive(Default)]
struct Kept {
    /// The piece that the pointer last said it is on (`on_hover`).
    pointed: Option<&'static str>,
    stops: Vec<(&'static str, gpui_kit::FocusHandle)>,
    shown: Vec<(&'static str, Glide<1>)>,
}

impl Kept {
    /// The stop of the Tab key that the piece of `who` is: made once, and the same from one frame to the next, so that the keyboard stays on it.
    fn stop(&mut self, who: &'static str, cx: &gpui_kit::App) -> gpui_kit::FocusHandle {
        if let Some((_, stop)) = self.stops.iter().find(|(name, _)| *name == who) {
            return stop.clone();
        }
        let stop = cx.focus_handle().tab_stop(true);
        self.stops.push((who, stop.clone()));
        stop
    }

    /// How much of the words of `who` shows at `now`, from none to whole, as it is told whether the piece is lit: a change turns the move where it is, with the speed it has, so a piece that is let go a moment
    /// after it was lit goes back from where it had got to and never jumps. Where motion is not wanted it is the end at once (`Glide::drawn`).
    fn level(&mut self, who: &'static str, lit: bool, now: Instant) -> f32 {
        let at = match self.shown.iter().position(|(name, _)| *name == who) {
            Some(at) => at,
            None => {
                self.shown.push((who, Glide::resting(springs::FADE, [0.0], now)));
                self.shown.len() - 1
            }
        };
        let glide = &mut self.shown[at].1;
        glide.retarget([if lit { 1.0 } else { 0.0 }], now);
        glide.drawn(now)[0].clamp(0.0, 1.0)
    }

    /// Whether a frame must be asked for so that the words go on coming or going.
    fn moving(&self, now: Instant) -> bool {
        self.shown.iter().any(|(_, glide)| glide.wants_frame(now))
    }
}

impl Workspace {
    /// The lines the foot has in this frame: none where the person turned the strip off (`limits_in_list`), where the window is another computer's (the numbers are read on this Mac), or where no agent of
    /// the window's list can tell its plan.
    pub(super) fn list_limit_lines(&self) -> Vec<Line> {
        if !self.config.limits_in_list || self.machine.is_some() {
            return Vec::new();
        }
        plan(&seen(&self.agents_on()))
    }

    /// `list_limit_lines` for agents that the caller has looked at already (`agents_on`): a Thread asks at every frame, and the look at the list's agents is made once for it.
    fn limit_lines_of(&self, on: &[(String, bool)]) -> Vec<Line> {
        if !self.config.limits_in_list || self.machine.is_some() {
            return Vec::new();
        }
        plan(&seen(on))
    }

    /// Whether the list says the plans of the agents itself in this frame: the strip is on (`limits_in_list`) and the list stands beside the panes (the drawer that comes over them for a moment
    /// does not count). Where the window has not been drawn yet its width is not known and the list is not there.
    pub(super) fn list_says_limits(&self) -> bool {
        self.config.limits_in_list && self.door_column(self.sidebar.window_now) == chrome_buttons::Column::Shown
    }

    /// What the window tells a Thread of the plan of its agent `who` (`ChatView::set_list_limits_source`): whether the list has a line for the agent in this frame, and then the line under the field leaves out
    /// its own, which would say the same words of the same agent (the plan is said in one place: the list's while the list is there, the Thread's where it is not), and whether the window knows that
    /// the agent asks for a sign-in.
    pub(super) fn limits_here(&self, who: &str) -> at_hand::Here {
        let on = self.agents_on();
        let mine = on.iter().find(|(name, _)| crate::agents::same_agent(name, who));
        let lines = if self.list_says_limits() { self.limit_lines_of(&on) } else { Vec::new() };
        here_for(who, &lines, mine)
    }

    /// How many pieces stand in the one row of the strip for `lines`, in a column `column` points wide (`fit`): the rest are behind the chip of `+N`. Each piece is measured as it is drawn, so that the
    /// height that the strip is given is the height that it has. No piece, no row.
    pub(super) fn list_limit_rows(&self, lines: &[Line], column: f32, window: &Window) -> Vec<usize> {
        if lines.is_empty() {
            return Vec::new();
        }
        let left = limits::showing_left();
        let widths: Vec<f32> = lines.iter().map(|line| piece_width(line, left, window)).collect();
        vec![fit(&widths, column - 2.0 * SIDE)]
    }

    /// The strip over the foot: a piece for each of the first of `lines` that the row has room for (`rows`, from `list_limit_rows`), the chip of `+N` for the others, and after them, in a column `column` points
    /// wide, the words of the piece that is lit (`lit_of`). It is named `side-limits` and, for each agent, `side-limits-AGENT`, with `-ring`, and `-words` (the figure and its period), `-window-0` (the figure) and
    /// `-period` of it where they are drawn (a piece that keeps its figure, and the lit piece), and `side-limits-more` for the chip. None where there is no piece, and then no name is left behind.
    pub(super) fn list_limits_strip(&self, lines: &[Line], rows: &[usize], column: f32, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if lines.is_empty() {
            return None;
        }
        let left = limits::showing_left();
        let shown = rows.first().copied().unwrap_or(lines.len()).clamp(1, lines.len());
        let kept = window.use_keyed_state(gpui_kit::ElementId::Name("side-limits-kept".into()), cx, |_, _| Rc::new(RefCell::new(Kept::default()))).read(cx).clone();
        let (now, by_key, view) = (crate::widgets::now(), window.last_input_was_keyboard(), window.current_view());

        // What the row is, measured once in each frame and the same whatever is lit: how wide the group of pieces is, how wide the widest words are that a lit piece would bring, and so whether there is room for them.
        let widths: Vec<f32> = lines[..shown].iter().map(|line| piece_width(line, left, window)).collect();
        let most = lines[..shown].iter().filter(|line| !keeps_figure(line)).map(|line| headline_width(line, left, window)).fold(0.0_f32, f32::max);
        let reveals = room_to_reveal(column - 2.0 * SIDE, group_width(&widths, shown < lines.len()), most);

        // Which piece is lit, and how much of its words shows.
        let stops: Vec<gpui_kit::FocusHandle> = lines[..shown].iter().map(|line| kept.borrow_mut().stop(line.who, cx)).collect();
        let keyed = lines[..shown].iter().zip(&stops).find(|(_, stop)| stop.is_focused(window)).map(|(line, _)| line.who);
        let pointed = kept.borrow().pointed.filter(|who| lines[..shown].iter().any(|line| line.who == *who));
        let lit = lit_of(pointed, keyed, by_key);
        let levels: Vec<f32> = lines[..shown].iter().map(|line| kept.borrow_mut().level(line.who, reveals && lit == Some(line.who) && !keeps_figure(line), now)).collect();
        if kept.borrow().moving(now) {
            window.request_animation_frame();
        }

        let pieces: Vec<gpui_kit::AnyElement> = lines[..shown].iter().zip(&stops).map(|(line, stop)| self.limits_piece(line, left, reveals, &kept, stop, view, cx)).collect();
        let more = (shown < lines.len()).then(|| self.limits_more(&lines[shown..], left, cx));
        let group = div().flex_none().flex().items_center().gap(px(GAP)).children(pieces).children(more);
        // The words of a lit piece stand over nothing in the free place, by their opacity alone (the box of the place is the row's height and they are centred in it).
        let words: Vec<gpui_kit::AnyElement> = lines[..shown]
            .iter()
            .zip(&levels)
            .filter(|(line, level)| **level > 0.0 && !keeps_figure(line))
            .map(|(line, level)| div().absolute().top_0().left_0().h(px(PIECE)).flex().items_center().opacity(*level).child(self.limits_words(line, left)).into_any_element())
            .collect();
        let free = reveals.then(|| div().flex_1().min_w_0().h(px(PIECE)).ml(px(REVEAL_GAP)).relative().overflow_hidden().children(words));
        let strip = div().flex_none().w_full().h(px(ROW)).px(px(SIDE)).flex().items_center().child(group).children(free);
        Some(probe::named(strip, || "side-limits".to_string()).into_any_element())
    }

    /// One piece of the strip: the mark of the agent in the middle of the thin ring of how much of its window is used, and, where the plan is almost used up, its figure and period beside the ring. A press on it
    /// opens the card of the plan over it and goes nowhere else, and the key does the same where the piece has the keyboard (it is a stop of the Tab key). A reader finds it as a button that is named by the agent and by
    /// each window in the direction of the figure (`limits_card::spoken`). Where the pointer comes onto it or goes it says so to `kept`, which the next frame reads (`lit_of`).
    #[allow(clippy::too_many_arguments)]
    fn limits_piece(&self, line: &Line, left: bool, reveals: bool, kept: &Rc<RefCell<Kept>>, stop: &gpui_kit::FocusHandle, view: gpui_kit::EntityId, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let who = line.who;
        let stem = format!("side-limits-{}", probe::slug(who, || "agent".to_string()));
        // Numbers that are old are drawn quietly: the agent's own words are in the tip and the card, with how long ago they were told.
        let ink = if line.old.is_some() { theme.text_faint } else { theme.text_dim };
        let ring = limit_ring(line, left, &theme);
        let face = div()
            .relative()
            .flex_none()
            .size(px(PIECE))
            .flex()
            .items_center()
            .justify_center()
            .child(probe::named(ring, {
                let name = format!("{stem}-ring");
                move || name
            }))
            .child(limits_card::mark(who, ink, WORDS));
        // The figure and its period never come apart: they are one box that does not shrink.
        let words = keeps_figure(line).then(|| self.limits_words(line, left));
        // The card that a press opens stands over the piece: what the piece says in a tip is the card's own words, and a tip over the card would hide them.
        let card_open = self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == CARD);
        let piece = div()
            .id(SharedString::from(stem.clone()))
            .flex_none()
            .h(px(PIECE))
            .flex()
            .items_center()
            .when(words.is_some(), |piece| piece.pr(px(design::SM)).gap(px(design::XS)))
            .shaped(Form::Press)
            .cursor_pointer()
            .lit_shaped(&theme, Lit::Row)
            .role(gpui_kit::Role::Button)
            .aria_label(SharedString::from(limits_card::spoken(who, &line.said, left)))
            .child(face)
            .children(words)
            .when(!card_open, |piece| piece.tooltip(limits_card::tip_of(tip_title(line, left, reveals), &line.said, left, theme)))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| this.open_limits_card(who, event.position(), window, cx)));
        let piece = crate::controls::key_stop(piece, stop, stem.clone(), &theme).on_hover({
            let kept = kept.clone();
            move |hovered: &bool, _, cx| {
                let mut kept = kept.borrow_mut();
                let was = kept.pointed;
                if *hovered {
                    kept.pointed = Some(who);
                } else if kept.pointed == Some(who) {
                    kept.pointed = None;
                }
                if kept.pointed != was {
                    cx.notify(view);
                }
            }
        });
        let piece = probe::named(piece, move || stem);
        // The test seam keeps the node, so that a test can read what a reader is offered (inert outside a test).
        #[cfg(test)]
        let piece = gpui_kit::TestSupportExt::test_support(piece);
        piece.into_any_element()
    }

    /// The words of a piece, named `side-limits-AGENT-words`: its figure and its period right after it (`limits_card::headline_words`), in the ink of the plan's standing, and the period quiet.
    fn limits_words(&self, line: &Line, left: bool) -> gpui_kit::Div {
        let theme = self.theme;
        let stem = format!("side-limits-{}", probe::slug(line.who, || "agent".to_string()));
        let words = limits_card::headline_words(&line.head, left, WORDS, figure_ink(line, &theme), theme.text_faint, &stem);
        probe::named(words, move || format!("{stem}-words"))
    }

    /// The chip at the end of the row for the agents that it had no room for (`fit`): `+2`, with a tip that says how many and what each of them says, and, to a reader, a button named by them. A press opens the
    /// menu of them (`open_limits_more`); the one that is picked there opens its card. The row is as tall with the chip as without it.
    fn limits_more(&self, hidden: &[Line], left: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let count = hidden.len();
        let title = tr_n!(count, "{n} more plan", "{n} more plans");
        let rows: Vec<(&'static str, String)> = hidden.iter().map(|line| (line.who, more_line(line, left))).collect();
        let lines: Vec<String> = rows.iter().map(|(who, said)| format!("{who}: {said}")).collect();
        let names = hidden.iter().map(|line| line.who).collect::<Vec<_>>().join(", ");
        let card_open = self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == MORE);
        let chip = div()
            .id(MORE_CHIP)
            .flex_none()
            .w(px(MORE_WIDTH))
            .h(px(PIECE))
            .flex()
            .items_center()
            .justify_center()
            .shaped(Form::Press)
            .cursor_pointer()
            .lit_shaped(&theme, Lit::Row)
            .text_size(px(WORDS))
            .text_color(theme.text_dim)
            .role(gpui_kit::Role::Button)
            .aria_label(SharedString::from(format!("{title}: {names}")))
            .child(SharedString::from(format!("+{count}")))
            .when(!card_open, |chip| chip.tooltip(crate::widgets::tip_stack_of(vec![(SharedString::from(title.clone()), None)], lines.clone(), None, theme)))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| this.open_limits_more(rows.clone(), event.position(), window, cx)));
        let chip = probe::named(chip, || "side-limits-more".to_string());
        // The test seam keeps the node, so that a test can read what a reader is offered (inert outside a test).
        #[cfg(test)]
        let chip = gpui_kit::TestSupportExt::test_support(chip);
        chip.into_any_element()
    }

    /// Opens the menu of the agents that the row had no room for, over the chip that was pressed: a line for each (`rows`: the agent and what it says), in the order of the row, with its mark and its name and the
    /// figure it says there (`8% wk`), and a press on a line opens the card of that agent's plan where the menu was (`open_limits_card_at`).
    fn open_limits_more(&mut self, rows: Vec<(&'static str, String)>, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (x, y) = (crate::scale::design(f32::from(at.x)), crate::scale::design(f32::from(at.y)) - PIECE / 2.0);
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(220.0));
            for (index, (who, said)) in rows.iter().cloned().enumerate() {
                let this = this.clone();
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: crate::mark::auto_logo(who), note: Some(said.clone().into()), ..Default::default() };
                        probe::named(controls::menu_line(who, look, true, theme), move || format!("{MORE}-{index}"))
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.open_limits_card_at(who, x, y, window, cx)).ok();
                    }),
                );
            }
            menu
        });
        let corner = if self.list_at_right() { gpui_kit::Anchor::BottomRight } else { gpui_kit::Anchor::BottomLeft };
        self.show_tab_menu(MORE, None, gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), popup, window, cx);
        if let Some(menu) = self.sidebar.menu.as_mut() {
            menu.rises = Some(corner);
        }
    }

    /// Opens the card of the plan of `who` over the line that was pressed (`limits_card::card_for`, the one drawing of the foot, the line under the field and the chip of the bar): the numbers, with the sign that
    /// asks again. The foot is at the window's bottom, so the card rises from the line, as the menu of the foot's own button does. A press on a line does only this: it never moves the person to another tab.
    fn open_limits_card(&mut self, who: &'static str, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        // The layer of a menu is given design points (`controls::popup_layer_from`): the pointer's place is in real ones. The card stands on the line's own top.
        let (x, y) = (crate::scale::design(f32::from(at.x)), crate::scale::design(f32::from(at.y)) - PIECE / 2.0);
        self.open_limits_card_at(who, x, y, window, cx);
    }

    /// The same where the place is given in design points already (the menu of the agents behind the chip opens it from where it stood).
    fn open_limits_card_at(&mut self, who: &'static str, x: f32, y: f32, window: &mut Window, cx: &mut Context<Self>) {
        // A menu that is open is let go of first, with the part of it that hears that it was dismissed: the card is another menu, and it must not be closed by the first one's goodbye.
        self.sidebar.menu = None;
        let at = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        let corner = if self.list_at_right() { gpui_kit::Anchor::BottomRight } else { gpui_kit::Anchor::BottomLeft };
        let live = std::rc::Rc::new(std::cell::Cell::new(self.theme));
        // The one way from the list to a sign-in is the card's own button: it shows where the agent asks for a sign-in and no numbers are left to show (`limits_card::card_for`).
        let this = cx.entity().downgrade();
        let door: limits_card::Door = std::rc::Rc::new(move |window: &mut Window, cx: &mut gpui_kit::App| {
            this.update(cx, |this, cx| this.sign_in_to(who, window, cx)).ok();
        });
        let popup = crate::controls::build_menu(window, cx, None, move |menu, _, _| {
            menu.min_w(px(limits_card::MENU_MIN)).max_w(px(limits_card::MENU_MAX)).item(limits_card::card_item(who.to_string(), None, Some(door.clone()), live.clone(), CARD))
        });
        self.show_tab_menu("limits-menu", None, at, popup, window, cx);
        if let Some(menu) = self.sidebar.menu.as_mut() {
            menu.rises = Some(corner);
        }
    }

    /// Opens the agent's own sign-in in a new tab, as the Agents page's `Sign in` does: the line that the catalogue has for it (with the ways that its last check remembered), run in a tab in the folder
    /// of the one that is open. Nothing is read of the agent's files and no token is touched.
    pub(super) fn sign_in_to(&mut self, who: &str, window: &mut Window, cx: &mut Context<Self>) {
        let merged = crate::catalogue::merged(&self.config);
        let Some(entry) = merged.entries.iter().find(|entry| agent_switch::same_agent(entry, who)) else { return };
        let ways = crate::catalogue::remembered_for(entry).map(|checked| checked.ways).unwrap_or_default();
        let line = entry.sign_in_line(&ways);
        self.sidebar.menu = None;
        self.open_tab_with(line, true, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::at_hand::Kind;
    use crate::limits::{Pace, Part, Period};

    fn part(percent: u32, pace: Pace) -> Part {
        Part { percent, fill: percent as f32 / 100.0, pace, resets_in: "3h 30m".to_string(), at: "17:00".to_string() }
    }

    fn said(five: Option<u32>, week: Option<u32>, month: Option<u32>) -> Said {
        let on = |percent: Option<u32>| percent.map(|percent| part(percent, Pace::On));
        Said { pools: Vec::new(), five: on(five), week: on(week), month: on(month), resets: None, old: None }
    }

    /// An agent that is on, here and signed in, that has told `said`: the facts that the window would read.
    fn one(who: &'static str, tells: Tells, said: Option<Said>) -> Seen {
        Seen { who, tells, said, ask: Ask::Idle, outcome: None, signed_out: false, here: true }
    }

    fn words(lines: &[Line]) -> Vec<String> {
        lines.iter().map(|line| format!("{}: {}", line.who, line.head.percent)).collect()
    }

    /// How the facts of an agent stand by the rule (`at_hand::kind`).
    fn stands(seen: &Seen) -> Option<Kind> {
        at_hand::kind(&at_hand::Facts { tells: seen.tells, said: seen.said.as_ref(), ask: &seen.ask, outcome: seen.outcome.as_ref(), signed_out: seen.signed_out, here: seen.here })
    }

    /// An agent that is on and here, standing as `kind`. The match has no wildcard: a state added to `Kind` stops this from compiling until it is named here.
    fn standing_as(kind: Kind) -> Seen {
        let by_itself = one("Codex", Tells::ByItself, None);
        match kind {
            Kind::Told => Seen { said: Some(said(Some(40), Some(10), None)), ..by_itself },
            Kind::Reading => Seen { ask: Ask::Asking, ..by_itself },
            Kind::NotRead => by_itself,
            Kind::PressToRead => one("Cursor Agent", Tells::ByPress, None),
            Kind::SignIn => Seen { outcome: Some(Outcome::SignIn), ..by_itself },
            Kind::CouldNot => Seen { outcome: Some(Outcome::Could("Codex did not answer".into())), ..by_itself },
            Kind::NothingCounted => Seen { outcome: Some(Outcome::NothingCounted), ..by_itself },
        }
    }

    #[test]
    fn an_agent_that_can_only_tell_by_itself_and_told_nothing_has_no_line_and_the_strip_takes_no_room() {
        assert!(plan(&[]).is_empty());
        assert_eq!(height(0), 0.0, "nothing of the list moves for an agent that has no piece");
        assert!(plan(&[one("Claude Code", Tells::OnItsOwn, None)]).is_empty(), "Claude Code tells by what it writes: before the first turn nothing is said, and nothing is drawn");
        // A reading with no window in it (a plan that told its name and nothing else) is no line either.
        assert!(plan(&[one("Codex", Tells::ByItself, Some(said(None, None, None)))]).is_empty());
    }

    // MENDED to the new fact: the list draws numbers and nothing else, so an agent that told nothing has no line in any state it stands in. It had one (`Reading…`, `Not read yet`, a door to its sign-in)
    // that came and went as a question was answered; its Thread and its card say the state now.
    #[test]
    fn an_agent_that_told_nothing_has_no_line_whatever_state_it_is_in() {
        for kind in Kind::ALL {
            let seen = standing_as(kind);
            assert_eq!(stands(&seen), Some(kind), "the agent stands as {kind:?}");
            assert_eq!(!plan(&[seen]).is_empty(), kind == Kind::Told, "{kind:?}: a line for numbers and for no state");
        }
        let asked = |ask: Ask, outcome: Option<Outcome>, signed_out| Seen { ask, outcome, signed_out, ..one("Antigravity", Tells::ByItself, None) };
        assert!(plan(&[asked(Ask::Idle, Some(Outcome::NoPlan), false)]).is_empty(), "an account with no plan to tell has none");
        assert!(plan(&[asked(Ask::Idle, None, true)]).is_empty(), "an agent that the window knows asks for a sign-in has none: its card has the door");
        assert!(plan(&[Seen { here: false, ..asked(Ask::Idle, None, false) }]).is_empty(), "nor has an agent whose program is not here");
    }

    // MENDED to the new fact: the strip has no sign of its own to ask again (the card that a press opens has it), so a line is the numbers and how old they are, and nothing about what could be done.
    #[test]
    fn a_failed_read_keeps_the_numbers_that_the_agent_told_and_does_not_replace_them_with_the_failure() {
        let old = Said { old: Some("as of 12m ago".into()), ..said(Some(40), Some(10), None) };
        let failed = Seen { outcome: Some(Outcome::Could("Antigravity did not answer".into())), ..one("Antigravity", Tells::ByItself, Some(old)) };
        let lines = plan(&[failed]);
        assert_eq!(words(&lines), ["Antigravity: 40"]);
        assert_eq!(lines[0].old.as_deref(), Some("12m ago"), "with the age that they are, said alone: the tip and the card have it");
        let fresh = plan(&[one("Antigravity", Tells::ByItself, Some(said(Some(40), None, None)))]);
        assert!(fresh[0].old.is_none(), "numbers that are fresh have no age");
        let claude = plan(&[one("Claude Code", Tells::OnItsOwn, Some(Said { old: Some("as of 20m ago".into()), ..said(Some(40), None, None) }))]);
        assert_eq!(claude[0].old.as_deref(), Some("20m ago"), "and Claude Code's, which is not asked, are as old as it said");
    }

    // MENDED to the new fact: the two agents that told nothing used to follow the numbers with a line of words each (`Not read yet`, `Press to read`); the list draws numbers and nothing else.
    #[test]
    fn the_agent_that_presses_most_comes_first_and_an_agent_that_told_nothing_has_no_line() {
        let seen = [
            one("Claude Code", Tells::OnItsOwn, Some(said(Some(20), Some(40), None))),
            one("Codex", Tells::ByItself, Some(said(Some(85), Some(10), Some(5)))),
            one("Antigravity", Tells::ByItself, None),
            one("Cursor Agent", Tells::ByPress, None),
        ];
        let lines = plan(&seen);
        assert_eq!(words(&lines), ["Codex: 85", "Claude Code: 40"], "the figure of an agent is the window of it that presses most: the week's 40 for Claude Code, whose 5 hours are at 20");
        assert_eq!(lines[0].head.level, Level::Warn, "85 is going: its figure is in the ink of a warning");
        assert_eq!(lines[1].head.level, Level::Ok);
        let windows = |line: &Line| limits_card::window_lines(&line.said, false).len();
        assert_eq!((windows(&lines[0]), windows(&lines[1])), (3, 2), "the tooltip says a line for each window that the agent told: Codex told three, Claude Code two");
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn quiet_subscriptions_stay_above_the_footer_when_the_thread_defers_to_the_list(cx: &mut gpui_kit::TestAppContext) {
        let _on = agent_switch::on_in_test(&[("Claude Code", false), ("Codex", false)]);
        let _claude = crate::testkit::limits::told_in_test("Claude Code", said(Some(0), None, None));
        let _codex = crate::testkit::limits::told_in_test("Codex", said(Some(23), Some(41), None));
        let (_guard, handle, ws, _clock) = tab_list_rows_tests::open(cx, &[(19731, "Thread")], false);
        let drawn = popover_kit::spots(cx, handle, "");
        for (agent, probe) in [("Claude Code", "side-limits-claude-code"), ("Codex", "side-limits-codex")] {
            assert!(cx.update(|cx| ws.read(cx).limits_here(agent).in_list));
            assert!(drawn[probe][1] < drawn["side-eye"][1]);
        }
    }

    #[test]
    fn two_agents_that_press_alike_keep_the_order_they_came_in() {
        let told = [one("Claude Code", Tells::OnItsOwn, Some(said(Some(30), None, None))), one("Codex", Tells::ByItself, Some(said(Some(30), None, None)))];
        assert_eq!(words(&plan(&told)), ["Claude Code: 30", "Codex: 30"]);
        let swapped = [told[1].clone(), told[0].clone()];
        assert_eq!(words(&plan(&swapped)), ["Codex: 30", "Claude Code: 30"]);
    }

    #[test]
    fn a_window_that_goes_faster_than_its_time_is_a_warning_at_any_figure() {
        let over = Said { five: Some(part(20, Pace::Over)), ..said(None, Some(10), None) };
        let lines = plan(&[one("Claude Code", Tells::OnItsOwn, Some(over))]);
        assert_eq!(lines[0].head.level, Level::Warn);
        assert_eq!(lines[0].head.percent, 20);
        // It warns where another window is more used: the figure is the tightest window's, and the warning is the plan's.
        let beside = Said { five: Some(part(20, Pace::Over)), ..said(None, Some(50), None) };
        let lines = plan(&[one("Claude Code", Tells::OnItsOwn, Some(beside))]);
        assert_eq!((lines[0].head.percent, lines[0].head.level), (50, Level::Warn));
    }

    #[test]
    fn from_nine_in_ten_used_the_plan_is_in_danger_as_the_rail_says_and_the_figure_is_the_one_that_presses_most() {
        let full = plan(&[one("Codex", Tells::ByItself, Some(said(Some(95), Some(10), None)))]);
        assert_eq!((full[0].head.percent, full[0].head.level), (95, Level::Danger));
        let going = plan(&[one("Codex", Tells::ByItself, Some(said(Some(89), Some(10), None)))]);
        assert_eq!((going[0].head.percent, going[0].head.level), (89, Level::Warn), "one under nine in ten is still only going");
    }

    /// What a piece of one agent says: the period of the window that presses most, how much of it is used, and how the plan stands.
    fn head_of(said: Said) -> (Period, u32, Level) {
        let lines = plan(&[one("Codex", Tells::ByItself, Some(said))]);
        assert_eq!(lines.len(), 1, "an agent that told a window has a piece");
        (lines[0].head.period, lines[0].head.percent, lines[0].head.level)
    }

    #[test]
    fn a_piece_says_the_period_of_the_window_that_presses_most_and_a_plan_that_has_only_a_week_has_no_five_hours_made_up() {
        // Codex on a plan that has only a week: the figure is the week's, with the week's period.
        assert_eq!(head_of(said(None, Some(8), None)), (Period::Week, 8, Level::Ok));
        assert_eq!(head_of(said(None, None, Some(8))), (Period::Month, 8, Level::Ok), "and a plan that has only a month says the month");
        // A high short window is the figure where the week is used less, and it warns.
        assert_eq!(head_of(said(Some(78), Some(8), None)), (Period::Five, 78, Level::Warn));
        // The week presses more, and where the 5 hours overtake it the figure goes to them: one rule, every time the facts change.
        assert_eq!(head_of(said(Some(30), Some(31), None)).0, Period::Week);
        assert_eq!(head_of(said(Some(32), Some(31), None)).0, Period::Five);
        // As used as each other: the order of the card, the 5 hours first, then the week, then the month.
        assert_eq!(head_of(said(Some(31), Some(31), None)).0, Period::Five);
        assert_eq!(head_of(said(None, Some(31), Some(31))).0, Period::Week);
    }

    #[test]
    fn an_exhausted_model_group_does_not_turn_the_whole_ring_red() {
        let now = 1_790_000_000;
        let pool = |name: &str, used| limits::PoolLimits {
            name: name.into(),
            five_hour: Some(limits::Window { used, resets_at: now + 3600 }),
            ..Default::default()
        };
        for (gemini, other, expected) in [(20.0, 100.0, 20), (100.0, 35.0, 35), (100.0, 100.0, 100)] {
            let limits = limits::Limits { pools: vec![pool("Gemini", gemini), pool("Other models", other)], seen_at: now, ..Default::default() };
            let lines = plan(&[one("Antigravity", Tells::ByItself, limits::said(&limits, now, 0))]);
            let line = &lines[0];
            assert_eq!(line.head.percent, expected);
            assert_eq!(line.head.level == Level::Danger, expected == 100);
            assert_eq!(line.said.pools.len(), 2);
        }
    }

    #[test]
    fn antigravity_uses_the_same_live_window_for_the_ring_and_the_figure_in_both_modes() {
        let now = 1_790_000_000;
        let told = limits::Limits {
            pools: Vec::new(),
            five_hour: Some(limits::Window { used: 15.0, resets_at: now + 3600 }),
            week: Some(limits::Window { used: 40.0, resets_at: now + 900 }),
            month: Some(limits::Window { used: 100.0, resets_at: now }),
            seen_at: now,
            plan: None,
        };
        for (elapsed, period, used) in [(0, Period::Week, 40), (900, Period::Five, 15)] {
            let said = limits::said(&told, now + elapsed, 0);
            let lines = plan(&[one("Antigravity", Tells::ByItself, said.clone()), one("Codex", Tells::ByItself, said)]);
            assert_eq!(lines[0].head, lines[1].head);
            let head = lines[0].head;
            assert_eq!((head.period, head.percent), (period, used));
            assert_eq!(limits_card::ring_share(head.percent, false), f64::from(used));
            assert_eq!(limits_card::ring_share(head.percent, true), f64::from(100 - used));
            assert_eq!(lines[0].old.is_some(), elapsed > limits::STALE);
        }
        assert!(plan(&[one("Antigravity", Tells::ByItself, limits::said(&told, now + 3600, 0))]).is_empty());
    }

    #[test]
    fn a_plan_that_used_nothing_is_a_piece_that_says_zero_and_has_the_period_of_the_first_window() {
        assert_eq!(head_of(said(Some(0), Some(0), None)), (Period::Five, 0, Level::Ok), "a zero is a figure, and the card's order breaks the tie");
        assert_eq!(head_of(said(None, Some(0), None)), (Period::Week, 0, Level::Ok));
    }

    #[test]
    fn the_chip_and_the_menu_behind_it_say_a_piece_as_the_piece_says_it_used_or_left() {
        let line = plan(&[one("Codex", Tells::ByItself, Some(said(None, Some(8), None)))]).remove(0);
        assert_eq!(more_line(&line, false), "8% wk");
        assert_eq!(more_line(&line, true), "92% left wk");
    }

    // MENDED to the new fact: the sign that waited while a question was out is the card's now; the strip says only that the numbers stay as they were told.
    #[test]
    fn a_question_that_is_out_leaves_the_numbers_in_place_and_a_zero_is_never_made_of_a_missing_one() {
        let old = Said { old: Some("as of 12m ago".into()), ..said(Some(40), Some(10), None) };
        let asking = Seen { ask: Ask::Asking, ..one("Antigravity", Tells::ByItself, Some(old)) };
        let lines = plan(&[asking]);
        assert_eq!((lines[0].head.period, lines[0].head.percent), (Period::Five, 40), "the numbers stay as they were told while the question is out");
        // Where nothing was told, or every window is over, there is no piece: not a piece of 0%.
        assert!(plan(&[Seen { ask: Ask::Asking, ..one("Antigravity", Tells::ByItself, None) }]).is_empty());
        assert!(plan(&[one("Codex", Tells::ByItself, Some(said(None, None, None)))]).is_empty());
    }

    #[test]
    fn the_window_looks_at_the_agents_of_its_list_in_the_order_they_are_listed_and_leaves_out_the_ones_that_are_off() {
        let on = vec![("Codex".to_string(), false), ("Claude Code".to_string(), false), ("Antigravity".to_string(), true)];
        let seen = seen(&on);
        let names: Vec<(&str, bool)> = seen.iter().map(|one| (one.who, one.signed_out)).collect();
        assert_eq!(names, [("Claude Code", false), ("Codex", false), ("Antigravity", true)], "the tellers' order, not the list's; omp, Grok and Cursor Agent are off, so no line");
        assert!(seen.iter().all(|one| one.said.is_none()), "nothing was told in this test");
    }

    #[test]
    fn the_strip_is_as_tall_as_its_rows_and_the_figure_says_used_or_left_as_the_bars_do() {
        assert_eq!(height(2), height(1) + ROW);
        assert_eq!(limits_card::figure(62, false), "62%");
        assert_eq!(limits_card::figure(62, true), "38% left");
        assert_eq!(limits_card::figure(100, true), "0% left");
        assert_eq!(limits_card::figure(130, true), "0% left", "a figure over a hundred never goes below nothing left");
    }

    /// The piece of one agent that told `percent` of its 5 hours and nothing else.
    fn five_hours(percent: u32) -> Line {
        plan(&[one("Codex", Tells::ByItself, Some(said(Some(percent), None, None)))]).remove(0)
    }

    #[test]
    fn a_piece_keeps_its_figure_beside_its_ring_only_where_the_plan_is_almost_used_up() {
        assert!(!keeps_figure(&five_hours(0)), "nothing used: a ring and no figure");
        assert!(!keeps_figure(&five_hours(48)));
        assert!(!keeps_figure(&five_hours(89)), "a plan that is going is told by the ink of its ring, and its figure comes with the pointer");
        assert!(keeps_figure(&five_hours(90)), "from nine in ten used the figure stays, as the rail's own danger begins");
        assert!(keeps_figure(&five_hours(100)));
        let over = Said { five: Some(part(20, Pace::Over)), ..said(None, None, None) };
        assert!(!keeps_figure(&plan(&[one("Codex", Tells::ByItself, Some(over))]).remove(0)), "faster than its time is a warning and not a danger");
    }

    #[test]
    fn a_piece_is_as_wide_as_it_is_tall_and_takes_room_for_words_only_where_it_keeps_them() {
        assert_eq!(piece_width_of(false, 0.0), PIECE, "no hole is left in the row for a figure that is not there");
        assert!(piece_width_of(true, 30.0) > PIECE + 30.0, "the words, and the room before and after them");
        assert_eq!(piece_width_of(true, 30.0) - piece_width_of(true, 20.0), 10.0, "and nothing else of it depends on the words");
        // The six agents whose plans can be read, none of them going: they stand together in the narrowest column the list has, and no chip is needed.
        let six = [PIECE; 6];
        assert_eq!(fit(&six, crate::sidebar::LEAST - 2.0 * SIDE), 6);
    }

    #[test]
    fn the_words_of_a_lit_piece_come_only_where_the_place_after_the_row_holds_the_widest_of_them() {
        // A row of 172 points with three pieces and the gaps between them: 80 are the group, and the place after it keeps `REVEAL_GAP` off it.
        let group = group_width(&[PIECE; 3], false);
        assert_eq!(group, 3.0 * PIECE + 2.0 * GAP);
        assert!(room_to_reveal(172.0, group, 172.0 - group - REVEAL_GAP), "the words that just fit are drawn");
        assert!(!room_to_reveal(172.0, group, 172.0 - group - REVEAL_GAP + 0.5), "and a half point more is no room: the tip says them");
        assert_eq!(group_width(&[PIECE; 3], true), group + GAP + MORE_WIDTH, "the chip of +N is part of the group");
        assert_eq!(group_width(&[], false), 0.0);
    }

    #[test]
    fn one_piece_is_lit_at_a_time_the_pointers_or_the_keys_by_what_the_last_input_was() {
        assert_eq!(lit_of(Some("Codex"), Some("Claude Code"), false), Some("Codex"), "the pointer was the last input: it lights what it is on, and the ring of the key stays dark");
        assert_eq!(lit_of(Some("Codex"), Some("Claude Code"), true), Some("Claude Code"), "a key was: the piece that has the keyboard, and the pointer's fill is held back");
        assert_eq!(lit_of(None, Some("Claude Code"), false), None, "a piece that has the keyboard but was left by a click or a move of the pointer is not lit");
        assert_eq!(lit_of(Some("Codex"), None, true), None);
        assert_eq!(lit_of(None, None, false), None);
    }

    #[test]
    fn the_tip_says_the_figure_where_there_is_no_room_for_the_words_and_never_twice() {
        let line = plan(&[one("Codex", Tells::ByItself, Some(said(None, Some(48), None)))]).remove(0);
        assert_eq!(tip_title(&line, false, true), "Codex", "the words are in the row: the tip is the agent's name");
        assert_eq!(tip_title(&line, false, false), "Codex \u{b7} 48% wk", "no room for them: the figure and its period are the tip's first line");
        assert_eq!(tip_title(&line, true, false), "Codex \u{b7} 52% left wk", "said as the bars say it");
        let full = five_hours(95);
        assert_eq!(tip_title(&full, false, false), "Codex", "a piece that keeps its figure has it beside its ring already");
    }

    #[test]
    fn the_words_of_a_piece_end_whole_where_it_is_lit_and_gone_where_it_is_not_each_piece_by_itself() {
        let second = std::time::Duration::from_secs(1);
        let start = crate::widgets::now();
        let mut kept = Kept::default();
        assert_eq!(kept.level("Codex", false, start), 0.0, "a piece that is not lit shows nothing");
        // The ends only, which hold whether or not the window moves things: where it does they are the end of the move, and where it does not they are the whole of it.
        kept.level("Codex", true, start + second);
        assert_eq!(kept.level("Codex", true, start + 9 * second), 1.0, "lit, its words are all there");
        assert_eq!(kept.level("Claude Code", false, start + 9 * second), 0.0, "the pieces are each their own: another that is not lit shows nothing");
        kept.level("Codex", false, start + 10 * second);
        assert_eq!(kept.level("Codex", false, start + 19 * second), 0.0, "and let go, its words are gone");
        assert_eq!(kept.shown.len(), 2, "a move of each, kept from one frame to the next");
    }

    // MENDED to the new fact: the pieces wrapped onto rows of their own where the column had no room (`rows`, a strip as tall as the rows that were drawn); the strip is ONE row now and the agents that
    // have no room in it are behind the chip of `+N` (`fit`).
    #[test]
    fn the_pieces_stand_in_one_row_and_the_ones_that_have_no_room_in_it_are_behind_the_chip() {
        let none: [f32; 0] = [];
        assert_eq!(fit(&none, 100.0), 0, "no piece, nothing to count");
        assert_eq!(fit(&[30.0], 100.0), 1);
        assert_eq!(fit(&[30.0, 30.0], 100.0), 2);
        // Three of 30 with a gap between them are 90 and 2 gaps wide: they stand together where the row has that, and where it has a point less the last is behind the chip, which stands after the
        // pieces that stay with a gap before it.
        let three = 90.0 + 2.0 * GAP;
        assert_eq!(fit(&[30.0, 30.0, 30.0], three), 3);
        assert_eq!(fit(&[30.0, 30.0, 30.0], three - 0.5), 2);
        // The chip takes its own room, so the pieces of a row that must have it are the ones that fit beside it.
        let two_and_the_chip = 60.0 + GAP + GAP + MORE_WIDTH;
        assert_eq!(fit(&[30.0, 30.0, 30.0], two_and_the_chip), 2);
        assert_eq!(fit(&[30.0, 30.0, 30.0], two_and_the_chip - 0.5), 1);
        // The agent that presses most is always in the row, however little room there is, and a piece that is wider than the whole row is that one piece.
        assert_eq!(fit(&[130.0, 30.0], 100.0), 1);
        assert_eq!(fit(&[30.0, 130.0, 30.0], 10.0), 1);
    }

    /// Whatever the pieces and the room: at least one piece is in the row, never more than there are, the pieces that are in it and the chip that stands for the rest are not wider than the room unless the
    /// first piece alone is, and a row that holds them all has no chip.
    #[test]
    fn the_row_holds_at_least_the_first_piece_and_what_it_holds_with_its_chip_fits_the_room() {
        let sets: [&[f32]; 5] = [&[44.0, 44.0, 44.0, 44.0], &[44.0, 100.0, 44.0], &[60.0, 60.0, 60.0], &[44.0], &[44.0, 44.0, 120.0, 44.0, 44.0, 44.0]];
        for widths in sets {
            for room in [60.0, 100.0, 172.0, 210.0, 400.0] {
                let count = fit(widths, room);
                assert!((1..=widths.len()).contains(&count), "{widths:?} in {room}: {count} pieces");
                let wide = widths[..count].iter().sum::<f32>() + GAP * (count - 1) as f32 + if count < widths.len() { GAP + MORE_WIDTH } else { 0.0 };
                assert!(count == 1 || wide <= room, "{widths:?} in {room}: {count} pieces and the chip are {wide} wide");
                assert!(count < widths.len() || widths.iter().sum::<f32>() + GAP * (widths.len() - 1) as f32 <= room || widths.len() == 1, "{widths:?} in {room}: all of them are said to fit");
            }
        }
    }

    // MENDED to the new fact: the Thread says a state that holds; `Reading…` and `Not read yet` are the moment before the first answer, which may be that there is no plan, and nobody says them.
    /// The list and the line under the field of a Thread say the plan of its agent between them: the numbers by the list, and every other state that holds by the Thread. Never both (a plan said twice), never
    /// neither (a state that nobody says), for each state that an agent that is on can stand as, except the two before the first answer, which nobody says.
    #[test]
    fn the_list_says_numbers_and_the_thread_says_every_other_state_that_holds_never_both_and_never_neither() {
        for kind in Kind::ALL {
            let seen = standing_as(kind);
            assert_eq!(stands(&seen), Some(kind), "the agent stands as {kind:?}");
            let lines = plan(std::slice::from_ref(&seen));
            assert_eq!(lines.len(), usize::from(at_hand::listed(kind)), "{kind:?}: the rule says whether the list has a line");
            let on = (seen.who.to_string(), false);
            let here = here_for(seen.who, &lines, Some(&on));
            assert_eq!(here.in_list, !lines.is_empty(), "{kind:?}: the Thread leaves its line out exactly where the list has one");
            assert_eq!(here.in_list || here.thread_says(kind), kind.holds(), "{kind:?}: the list says it {}, the Thread says it {}", here.in_list, here.thread_says(kind));
            assert!(!(here.in_list && here.thread_says(kind)), "{kind:?}: a plan is never said twice");
            // Where the list is not there (turned off, too narrow, another computer's window) every state that holds is the Thread's.
            let alone = here_for(seen.who, &[], Some(&on));
            assert!(!alone.in_list && alone.thread_says(kind) == kind.holds(), "{kind:?}: with no list the Thread says it if it holds");
        }
    }

    #[test]
    fn what_the_window_tells_a_thread_is_whether_its_agent_has_a_line_whether_it_asks_for_a_sign_in_and_whether_it_is_on() {
        let lines = plan(&[one("Codex", Tells::ByItself, Some(said(Some(30), None, None)))]);
        let codex = ("Codex".to_string(), false);
        assert_eq!(here_for("Codex", &lines, Some(&codex)), at_hand::Here { in_list: true, signed_out: false, on: true });
        assert!(!here_for("Claude Code", &lines, Some(&("Claude Code".to_string(), true))).in_list, "a line of another agent is not its line");
        assert!(here_for("Claude Code", &lines, Some(&("Claude Code".to_string(), true))).signed_out, "the window knows that it asks for a sign-in");
        assert_eq!(here_for("Codex", &[], None), at_hand::Here { in_list: false, signed_out: false, on: false }, "an agent that is off is not on");
    }

    /// What can happen to one agent that is on: a question goes out and comes to something, the person switches it off or on, its numbers are void (the account is another, or every window it told is past
    /// its reset), and the window hears that it asks for a sign-in or that it does not.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Step {
        Asked,
        NoPlan,
        SignIn,
        CouldNot,
        NothingCounted,
        Told,
        SwitchedOff,
        SwitchedOn,
        NumbersVoid,
        HearsSignedOut,
        HearsSignedIn,
    }

    const STEPS: [Step; 11] = [
        Step::Asked,
        Step::NoPlan,
        Step::SignIn,
        Step::CouldNot,
        Step::NothingCounted,
        Step::Told,
        Step::SwitchedOff,
        Step::SwitchedOn,
        Step::NumbersVoid,
        Step::HearsSignedOut,
        Step::HearsSignedIn,
    ];

    /// What the window knows of one agent, changed by each step as the window's own memory is (`at_hand::note`, `limits::said_for`, `agents_on`).
    #[derive(Clone)]
    struct Agent {
        on: bool,
        said: Option<Said>,
        ask: Ask,
        outcome: Option<Outcome>,
        signed_out: bool,
    }

    impl Agent {
        fn ended(&mut self, outcome: Outcome) {
            self.ask = Ask::Idle;
            self.outcome = Some(outcome);
        }

        fn after(&self, step: Step) -> Agent {
            let mut next = self.clone();
            match step {
                Step::Asked => next.ask = Ask::Asking,
                Step::NoPlan => next.ended(Outcome::NoPlan),
                Step::SignIn => next.ended(Outcome::SignIn),
                Step::CouldNot => next.ended(Outcome::Could("Codex did not answer".into())),
                Step::NothingCounted => next.ended(Outcome::NothingCounted),
                Step::Told => {
                    next.ended(Outcome::Told);
                    next.said = Some(said(Some(40), Some(10), None));
                }
                Step::SwitchedOff => next.on = false,
                Step::SwitchedOn => next.on = true,
                Step::NumbersVoid => {
                    next.said = None;
                    next.outcome = None;
                    next.ask = Ask::Idle;
                }
                Step::HearsSignedOut => next.signed_out = true,
                Step::HearsSignedIn => next.signed_out = false,
            }
            next
        }

        /// The lines that the list has for it: none where it is switched off (the list has only the agents that are on).
        fn lines(&self) -> Vec<Line> {
            if !self.on {
                return Vec::new();
            }
            plan(&[Seen { who: "Codex", tells: Tells::ByItself, said: self.said.clone(), ask: self.ask.clone(), outcome: self.outcome.clone(), signed_out: self.signed_out, here: true }])
        }
    }

    /// Every order of up to `depth` steps from `before`: after each step the list has a line for numbers and for nothing else, and a line goes only where the agent is switched off or its numbers are void.
    /// How many orders were looked at is counted into `looked`.
    fn walk(before: &Agent, depth: usize, path: &mut Vec<Step>, looked: &mut usize) {
        if depth == 0 {
            return;
        }
        let was = before.lines().len();
        for step in STEPS {
            let after = before.after(step);
            path.push(step);
            let now = after.lines().len();
            assert_eq!(now, usize::from(after.on && after.said.is_some()), "a line is numbers and nothing else: {path:?}");
            let may_go = matches!(step, Step::SwitchedOff | Step::NumbersVoid);
            assert!(now >= was || may_go, "a line went by itself: {path:?}");
            assert!(height(now) >= height(was) || may_go, "the strip got shorter by itself: {path:?}");
            *looked += 1;
            walk(&after, depth - 1, path, looked);
            path.pop();
        }
    }

    /// Nothing comes to the list and goes again as questions are answered: whatever order the answers come in, the set of lines only grows, except where the agent is switched off or its numbers are void. This
    /// fails for any state that is drawn on the list and then replaced by another answer (`Reading…` that ends in no plan, a door that ends in numbers that are not there).
    #[test]
    fn nothing_appears_on_the_list_and_goes_again_whatever_order_the_answers_come_in() {
        let start = Agent { on: true, said: None, ask: Ask::Idle, outcome: None, signed_out: false };
        let mut looked = 0;
        walk(&start, 4, &mut Vec::new(), &mut looked);
        assert_eq!(looked, (1..=4).map(|depth| STEPS.len().pow(depth)).sum::<usize>(), "every order of up to four steps was looked at");
    }
}
