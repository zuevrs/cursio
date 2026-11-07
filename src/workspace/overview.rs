//! All the tabs at once, as small cards, each with a live miniature of what its screen shows. With six agents going the
//! one that needs you is found by seeing it, and not by reading names.
//!
//! It is a panel over the panes, under the bar, with the panes dimmed behind it. While it is open the cards are made
//! again every half second (the tabs go on working); closed, there is no timer and no miniature is made. Only the
//! rows of cards that are in view are drawn, so that forty tabs open as quickly as six.

use super::*;
use crate::design::{self, Surface as _, Tone};
use crate::theme::{mix, to_hsla};
use crate::thumb;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::{BorderStyle, Bounds, ContentMask, Corners, Div, Pixels, fill, quad, size};

/// The cards of the Board: their facts, their buttons, and what is read for them.
mod board;
/// What a button of a card does: the card of a tab on the strip, which asks for the person, has the two of the Board's. `OfferPressed` is
/// an offer of an ask that was pressed (the Board's `Pressed`, which this file's `Pressed` of the bar's door is not), which the bar over a
/// Manager's field presses the same way (`Workspace::family_choose`).
pub(super) use board::{Act, Pressed as OfferPressed};
/// Stop on the card of an agent at work: how a press stands (`Stop`), what the card says while it waits, and what it does to the agents.
mod stop;
/// Merge on the card of a task that is done: when its pull request is ready, what its card says before and after, and what the Board keeps
/// of a merge that was made.
mod merge;
/// How the trays move: a card growing under the pointer, flying to another tray, and how a tray stacks its cards.
mod motion;
/// The last steps of an agent, and the words of time on a card.
pub(super) mod steps;
/// The Board and the List drawn: trays, cards, rows, and the header over them.
mod trays;
/// The Timeline drawn: a lane for each agent and a pill for each run along the last half hour (`crate::timeline` works out where).
mod timeline;
/// What a line of words does when it has less room than it needs: it is cut at a word with all of it in a tooltip, or it is said in a
/// shorter form that is a whole sentence too.
mod fit;
/// A form that comes up over the overview and goes, in a window of GPUI's test platform.
#[cfg(all(test, feature = "offscreen"))]
mod form_over;
/// The bar's one door: what a press does from each form, the key of Show All Tabs, and when the glyph is lit.
#[cfg(all(test, feature = "offscreen"))]
mod bar_door_tests;
/// The Answer and the Open of the Board and the Timeline, and where the keyboard is in the thread they bring up.
#[cfg(all(test, feature = "offscreen"))]
mod answer_tests;
/// The card of a tab whose folder has no git: no "clean", no Review and no Ship.
#[cfg(all(test, feature = "offscreen"))]
mod board_folder_tests;
/// Tab in the overview: its own stops, no leaving it, and Return on a button of the choice of view.
#[cfg(all(test, feature = "offscreen"))]
mod keys_tests;
/// H, J, K and L in the overview go where the arrows go (`build96`, t6).
#[cfg(all(test, feature = "offscreen"))]
mod hjkl_tests;
/// The card of a tab whose programs all ended: its picture veiled, what became of it in words, a Restart button, and a close button that shows (`b506`).
#[cfg(all(test, feature = "offscreen"))]
mod ended_tests;
/// Where a card lies once the pull request of its branch is one of the facts: the one function that says it (`classify_tab` is its first step).
mod placing;

/// How wide a card is let be: the grid has as many columns as fit at the least, and the cards fill the width up to the
/// most.
const CARD_MIN: f32 = 220.0;
const CARD_MAX: f32 = 280.0;
const CARD_GAP: f32 = 12.0;
/// The room between the panel's edge and the cards.
const PANEL_PAD: f32 = 24.0;
/// Where the grid's first row begins: under the line that the pill of the ways to tell the tabs stands in. That line is as high as the
/// header of the Board (`trays::HEADER_H`, where "New task" is), so that the pill is in one place in all four ways and not 10 points
/// higher in this one.
const GRID_TOP: f32 = trays::HEADER_H;
/// The room under the last row, for the line of keys.
const FOOT_ROOM: f32 = PANEL_PAD + 14.0;
/// How much of the panes behind the Grid hides once it has come: all of it. The panes are still drawn under it (the panel fades in over
/// them and out again), but a ground that let five parts in a hundred through showed the head and the first line of the active pane above
/// the cards, like a layer that did not go away (audit of 2026-10-20, S3-16).
const VEIL: f32 = 1.0;
/// The row under the picture: the mark, the title, how it stands, the close button.
const TITLE_HEIGHT: f32 = 34.0;
/// The picture of a card is 16 wide to 10 high.
const PICTURE_RATIO: f32 = 0.625;
/// The corner of a card of the overview, in its Grid, its Board and its List: the corner of a card that stands in a tray of cards
/// (`anatomy::CORNER_IN`).
const CARD_CORNER: f32 = crate::design::card::CORNER_IN;
/// How often the miniatures are made again while the overview is open.
const REPAINT_EVERY: Duration = Duration::from_millis(500);
/// How the cards come up: the first few start this far apart (the rest come with the last of them, so that forty tabs are
/// no longer a wait than eight), and each starts a little under its size.
const ENTER_STEP: Duration = Duration::from_millis(20);
const ENTER_STAGGERED: usize = 8;
const ENTER_FROM: f32 = 0.96;
/// How long it takes to go: fast, since a card was just picked and the person wants the tab.
const EXIT: Duration = widgets::Motion::FAST;

/// How far along its way a card is when the overview was opened `entered` ago, or began to close `leaving` ago: 0 is not
/// yet, 1 is whole and in its place. They come one after the other, and go all together. Where motion is not wanted (`on`
/// is false) they are whole from the first frame.
pub(super) fn card_way(on: bool, entered: Duration, leaving: Option<Duration>, ix: usize) -> f32 {
    if !on {
        return 1.0;
    }
    match leaving {
        Some(gone) => 1.0 - (gone.as_secs_f32() / EXIT.as_secs_f32()).min(1.0),
        None => {
            let total = widgets::stagger_total(ENTER_STAGGERED, ENTER_STEP, widgets::FADE);
            let done = (entered.as_secs_f32() / total.as_secs_f32()).min(1.0);
            widgets::stagger(done, ix, ENTER_STAGGERED, ENTER_STEP, widgets::FADE)
        }
    }
}

/// What the Grid stands on when it is whole: black on a dark window, and on a light one the paper a little greyed so that the cards
/// stand out of it (dark text on a black veil would stay dark). Opaque, so that no text of the pane under it is among what the Grid shows.
pub(super) fn grid_ground(theme: &Theme) -> Hsla {
    match theme.appearance {
        Appearance::Dark => gpui_kit::black().opacity(VEIL),
        Appearance::Light => mix(to_hsla(theme.term.bg), gpui_kit::black(), 0.07).opacity(VEIL),
    }
}

/// How much of the veil over the panes there is, by the same clock: it is there as the first card comes, and goes with them.
pub(super) fn veil_way(on: bool, entered: Duration, leaving: Option<Duration>) -> f32 {
    if !on {
        return 1.0;
    }
    match leaving {
        Some(gone) => 1.0 - widgets::settle((gone.as_secs_f32() / EXIT.as_secs_f32()).min(1.0)),
        None => widgets::settle((entered.as_secs_f32() / widgets::FADE.as_secs_f32()).min(1.0)),
    }
}

/// Whether the overview is still coming or going, and so wants another frame: nothing else asks for one, and once it
/// has stopped asking there is no timer and no animation left running.
pub(super) fn is_moving(on: bool, entered: Duration, leaving: Option<Duration>) -> bool {
    on && match leaving {
        Some(gone) => gone < EXIT,
        None => entered < widgets::stagger_total(ENTER_STAGGERED, ENTER_STEP, widgets::FADE),
    }
}

/// Whether the overview is over by itself, asked before each frame: the palette is up (it has the keyboard), another tab is in front than the
/// one it was opened over (a click on the strip), or the keyboard is somewhere that is not the overview, which means the person has moved on.
/// The form of a task that came up over it (`form_open`) is the one place the keyboard may be besides the overview: it is where the person
/// went on purpose, over the overview and not away from it, and the form gives the keyboard back when it goes (`keyboard_after_form`).
pub(super) fn overview_left(palette_open: bool, front_is_active: bool, focused: bool, form_open: bool) -> bool {
    palette_open || !front_is_active || !(focused || form_open)
}

/// Whether the half-second overview timer asks for a new frame: only the miniature grid draws live screens, and only
/// when at least one visible tab's pane has changed since the last grid frame.
pub(super) fn overview_ticks(mode: ViewMode, any_visible_changed: bool) -> bool {
    mode == ViewMode::Grid && any_visible_changed
}

/// How many cards lie in a row of a panel `width` wide, and how wide each is: as many as fit at the least width, filling
/// the room up to the most. A window narrower than a card gets one, as wide as the window.
pub(super) fn columns_for(width: f32) -> (usize, f32) {
    let cols = (((width + CARD_GAP) / (CARD_MIN + CARD_GAP)).floor() as usize).max(1);
    let card = (width - CARD_GAP * (cols - 1) as f32) / cols as f32;
    (cols, if width < CARD_MIN { width.max(1.0) } else { card.clamp(CARD_MIN, CARD_MAX) })
}

/// Which way an arrow goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Left,
    Right,
    Up,
    Down,
}

/// Where an arrow takes the keyboard among `count` cards that lie `cols` to a row. Left and right go card by card and
/// wrap round the whole grid; up and down go by rows and wrap round the column: past the last row it is the first, and
/// where the row that is gone to is short, its last card is.
pub(super) fn step(at: usize, count: usize, cols: usize, way: Way) -> usize {
    if count == 0 {
        return 0;
    }
    let cols = cols.clamp(1, count);
    let at = at.min(count - 1);
    let last_row = (count - 1) / cols;
    match way {
        Way::Left => (at + count - 1) % count,
        Way::Right => (at + 1) % count,
        Way::Down if at + cols < count => at + cols,
        // On the last row: round to the top of the column. Above it, and the row below is short: its last card.
        Way::Down if at / cols == last_row => at % cols,
        Way::Down => count - 1,
        Way::Up if at >= cols => at - cols,
        Way::Up => (last_row * cols + at).min(count - 1),
    }
}

    /// Where an arrow takes the keyboard among the lanes of the Board (three: `trays::lanes_of`; any number of columns will do).
    /// Up and down move within the current lane and wrap; left and right jump to the nearest non-empty lane in that
    /// direction (wrapping around) at the same row index, clamped to that lane's length.
    pub(super) fn step_board(by_col: &[Vec<usize>], at: usize, way: Way) -> usize {
        let lanes = by_col.len();
        let non_empty: Vec<usize> = (0..lanes).filter(|&c| !by_col[c].is_empty()).collect();
        if non_empty.is_empty() {
            return 0;
        }
        // Keys that are on no card (the Board was opened over a plain shell, which has none, S3-12; or the "+" card of the Grid) land on
        // the first card, as the List's do, and do not step from it.
        let Some((col, row)) = (0..lanes).find_map(|c| by_col[c].iter().position(|&ix| ix == at).map(|r| (c, r))) else {
            return by_col[non_empty[0]][0];
        };
        match way {
            Way::Up => {
                let members = &by_col[col];
                if members.is_empty() {
                    return by_col[non_empty[0]][0];
                }
                members[(row + members.len() - 1) % members.len()]
            }
            Way::Down => {
                let members = &by_col[col];
                if members.is_empty() {
                    return by_col[non_empty[0]][0];
                }
                members[(row + 1) % members.len()]
            }
            Way::Left => {
                for step_idx in 1..=lanes {
                    let next_col = (col + lanes - step_idx) % lanes;
                    let members = &by_col[next_col];
                    if !members.is_empty() {
                        return members[row.min(members.len() - 1)];
                    }
                }
                at
            }
            Way::Right => {
                for step_idx in 1..=lanes {
                    let next_col = (col + step_idx) % lanes;
                    let members = &by_col[next_col];
                    if !members.is_empty() {
                        return members[row.min(members.len() - 1)];
                    }
                }
                at
            }
        }
    }

/// Where an arrow takes the keyboard in the List: its rows are one column, the ones that need you first, then those that run, those to
/// review and those that are done (`Laid::by_state`: each row under its own state, a family's rows apart where their states differ), and
/// every arrow goes one row, round the whole of it.
pub(super) fn step_list(by_state: &[Vec<usize>; 4], at: usize, way: Way) -> usize {
    let rows: Vec<usize> = by_state.iter().flatten().copied().collect();
    let Some(here) = rows.iter().position(|&ix| ix == at) else {
        return rows.first().copied().unwrap_or(0);
    };
    let next = match way {
        Way::Up | Way::Left => (here + rows.len() - 1) % rows.len(),
        Way::Down | Way::Right => (here + 1) % rows.len(),
    };
    rows[next]
}

/// Where an arrow takes the keyboard on the Timeline. `lanes` has, for each lane in the order it is drawn, where the middle of each of its
/// pills is along the track (left to right); `at` is the lane and the pill the keys are on, or none while the keys have not been on it yet.
/// Left and right go pill by pill along the lane and wrap round it; up and down go lane by lane, over the lanes that have no pill, round
/// the whole of it, to the pill of the lane that is nearest in time to the one left (of two as near, the later). Where the keys are not
/// on a pill that is there, or are nowhere yet, an arrow lands on the pill of the first lane that is the latest of it (what is going on
/// now is what a person came to see), and a Timeline with no pill has nowhere to go.
pub(super) fn step_timeline(lanes: &[Vec<f32>], at: Option<(usize, usize)>, way: Way) -> (usize, usize) {
    let with_pills: Vec<usize> = (0..lanes.len()).filter(|&lane| !lanes[lane].is_empty()).collect();
    let Some(&first) = with_pills.first() else {
        return (0, 0);
    };
    let Some((lane, pill)) = at.filter(|&(lane, pill)| lanes.get(lane).is_some_and(|centres| pill < centres.len())) else {
        return (first, lanes[first].len() - 1);
    };
    let along = lanes[lane].len();
    match way {
        Way::Left => (lane, (pill + along - 1) % along),
        Way::Right => (lane, (pill + 1) % along),
        Way::Up | Way::Down => {
            let here = with_pills.iter().position(|&one| one == lane).unwrap_or(0);
            let next = if way == Way::Up { (here + with_pills.len() - 1) % with_pills.len() } else { (here + 1) % with_pills.len() };
            let target = with_pills[next];
            let from = lanes[lane][pill];
            let nearest = lanes[target]
                .iter()
                .enumerate()
                .min_by(|(a, x), (b, y)| (*x - from).abs().total_cmp(&(*y - from).abs()).then(b.cmp(a)))
                .map_or(0, |(ix, _)| ix);
            (target, nearest)
        }
    }
}

/// How a tab stands on the Board for the place of its card: the tray it is in on its own, how it stands in the one order of agents, and
/// the tab that holds a pane which began a pane of this tab (the head of its family), when that is another tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Placed {
    pub(super) column: Column,
    /// The tray the tab would be in if nothing had rung or ended while the person was away: what its panes do and nothing more. A tab that
    /// is only unread is in the first tray (`column`) and this says which state it is in really, which is where the List puts its row when
    /// the row does not call for the person (`Laid::by_state`).
    pub(super) plain: Column,
    pub(super) stand: crate::activity::Stand,
    pub(super) head: Option<usize>,
    /// There is no agent in the tab, only plain shells: it has no card on the Board and no row in the List, which tell of agents (S3-12).
    /// It stays in the tab strip, in the sidebar and in the Grid.
    pub(super) shell: bool,
}

/// How the cards of the Board and the rows of the List lie. A family is together: the card of the head, and under it the cards of the
/// tabs that it began (smaller, each saying how it stands itself), in the tray of the member of the family that most wants the person,
/// so that what asks is found where it always is. The keys go through the trays in this order, down a family from its head, and
/// `step_board` and `step_list` need no other rule for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Laid {
    /// The tabs of each tray, in the order they are drawn: a family together, its head first, then the tabs that it began.
    pub(super) by_col: [Vec<usize>; 4],
    /// The rows of the List: the same tabs, each under the heading of its own state and not in the tray of its family, so that a family's
    /// rows stand together only where they share a state. They are in the order of the trays, which keeps a family's cards in a row where
    /// they do, and the keys of the List go through them in this order.
    pub(super) by_state: [Vec<usize>; 4],
    /// The tab that each tab stands under, when its card is one of a family (a tab that nothing else began, or that began others, is the
    /// head of its own).
    pub(super) under: Vec<Option<usize>>,
    /// The tabs that stand under each tab, in the order of their cards.
    pub(super) kids: Vec<Vec<usize>>,
    /// The tray that each tab is in by what it does itself, as its card says it (a card under a head can be in another tray than its
    /// head's).
    pub(super) own: Vec<Column>,
    /// Whether the card of each tab is one that calls for the person, as the hint over the Board, the number on its button and the head of
    /// the first tray count them: its tab asks or failed, or it wants a look (it ended unseen) and nothing of its family asks or failed. A
    /// card of a family that has one that asks, and that did no more than end unseen, is in the first tray only with the family.
    pub(super) calls: Vec<bool>,
    /// Whether each tab has a card on the Board and a row in the List: not a tab of plain shells, which tell of no agent (`Placed::shell`).
    pub(super) shown: Vec<bool>,
}

impl Laid {
    /// Whether the tab at `ix` has a card on the Board and a row in the List.
    pub(super) fn shows(&self, ix: usize) -> bool {
        self.shown.get(ix).copied().unwrap_or(false)
    }

    /// How many cards the Board has, and rows the List: the tabs that have an agent in them.
    pub(super) fn cards(&self) -> usize {
        self.shown.iter().filter(|&&shown| shown).count()
    }

    /// How many cards call for the person.
    pub(super) fn needs(&self) -> usize {
        self.calls.iter().filter(|&&calls| calls).count()
    }

    /// The number that the head of the tray in `slot` shows: for the first tray the cards that call for the person, and not the ones that
    /// are only there with their family (the manager's own card and the panes of its family that did not ask, which stand under their head
    /// and say how they stand themselves), so that it is the number that the bar and the Board's button say; for the others all of their
    /// cards. The head says it with the number of cards the tray holds when that is more (`head_count`: `2 of 4`).
    pub(super) fn head(&self, slot: usize) -> usize {
        let cards = &self.by_col[slot];
        if slot != 0 {
            return cards.len();
        }
        cards.iter().filter(|&&ix| self.calls.get(ix).copied().unwrap_or(true)).count()
    }

    /// The number that the heading of the List's section in `slot` shows: its rows, every one of which is of the state that the heading
    /// says (`by_state`: the first holds only what calls for the person), so that the number and the rows are the same count.
    pub(super) fn list_head(&self, slot: usize) -> usize {
        self.by_state[slot].len()
    }
}

/// The number in the pill of a head: how many of the tray's cards are what the head says (`Laid::head`), and where the tray holds more cards
/// than that, `2 of 4`. The rest are there with their family and each of them says how it stands itself (`Face::word`), so the number is
/// one that can be checked against the cards under it, and no more words than that follow it (a head used to add `+2 manager's`).
pub(super) fn head_count(number: usize, cards: usize) -> String {
    if cards > number { format!("{number} of {cards}") } else { number.to_string() }
}

/// What the head of a tray says of its cards in one line, for a script, as it is drawn: the label and `head_count`.
pub(super) fn head_as_drawn(column: Column, number: usize, cards: usize) -> String {
    format!("{} {}", column.label(), head_count(number, cards))
}

/// The head of a tray whose cards are all of its own state, in one line: the label and the number.
#[cfg(test)]
pub(super) fn head_words(column: Column, count: usize) -> String {
    head_as_drawn(column, count, count)
}

/// For each of the tabs, whose panes are `tabs`, the tab that holds a pane which began one of its panes, when that is another tab: the
/// head of its family, as the window is told who began whom (`parent_of`). A pane that began one of its own tab's makes no other card.
pub(super) fn heads_of(tabs: &[Vec<PaneId>], parent_of: impl Fn(PaneId) -> Option<PaneId>) -> Vec<Option<usize>> {
    tabs.iter()
        .enumerate()
        .map(|(ix, panes)| {
            panes.iter().find_map(|&pane| {
                let parent = parent_of(pane)?;
                tabs.iter().position(|other| other.contains(&parent)).filter(|&head| head != ix)
            })
        })
        .collect()
}

/// Where each card goes: families, with what the Board says of them (see `Laid`). The head of a tab is found all the way up, so that a tab
/// that a tab under a head began stands under the head too (one level is drawn; a family is not a tree of cards). A tab whose heads go
/// round (what the window was told cannot be right) or lead to a tab that is not there is alone. Of the tabs that are alone and of the
/// heads, what asks comes first in the first tray, as everywhere (`activity::Stand`), and the cards of the others stay in the order of
/// the tabs, so that they do not move while their agents work; under a head, the cards are in the same order by how each stands.
pub(super) fn lay_out(tabs: &[Placed]) -> Laid {
    let count = tabs.len();
    let slot_of = |column: Column| Column::ALL.iter().position(|&one| one == column).unwrap_or(0);
    // A tab of plain shells has no card (S3-12): it is in no tray, it is under no head, and what it began (a card does not stand under
    // a card that is not there) is alone.
    let shown = |ix: usize| !tabs[ix].shell;
    let top_of = |from: usize| {
        let mut at = from;
        for _ in 0..=count {
            match tabs[at].head.filter(|&head| head < count && head != at && shown(head)) {
                Some(head) => at = head,
                None => return at,
            }
        }
        from
    };
    let mut under: Vec<Option<usize>> = vec![None; count];
    let mut kids: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (ix, slot) in under.iter_mut().enumerate().filter(|&(ix, _)| shown(ix)) {
        let top = top_of(ix);
        if top != ix {
            *slot = Some(top);
            kids[top].push(ix);
        }
    }
    for kin in &mut kids {
        kin.sort_by_key(|&ix| (tabs[ix].stand, ix));
    }
    // What asks or failed calls for the person wherever it is. A card that only wants a look (it ended unseen) calls too, unless the family
    // it is of has a card that asks or failed: that one calls for the person, and the others travel with it.
    let speaks = |ix: usize| matches!(tabs[ix].stand, crate::activity::Stand::NeedsYou | crate::activity::Stand::Failed);
    // A card whose own state puts it in the first tray (`plain`: not a ring, which is how a card only wants a look) calls for the person by
    // itself: one that asks or failed, and one whose pull request fails or has a review that asks for changes (`placing.rs`), which asks
    // nothing of its agent and is no less a call for being in a family where another card asks.
    let calls: Vec<bool> = (0..count)
        .map(|ix| {
            let top = under[ix].unwrap_or(ix);
            shown(ix)
                && (speaks(ix)
                    || tabs[ix].plain == Column::NeedsInput
                    || (tabs[ix].column == Column::NeedsInput && !speaks(top) && !kids[top].iter().any(|&kid| speaks(kid))))
        })
        .collect();
    // A family stands in the tray, and in the place of the order, of the member that most wants a look.
    let mut families: Vec<(usize, Option<crate::activity::Stand>, usize)> = (0..count)
        .filter(|&ix| under[ix].is_none() && shown(ix))
        .map(|top| {
            let members = || std::iter::once(top).chain(kids[top].iter().copied());
            let slot = members().map(|ix| slot_of(tabs[ix].column)).min().unwrap_or(0);
            let stand = members().map(|ix| tabs[ix].stand).min();
            (slot, stand.filter(|_| slot == 0), top)
        })
        .collect();
    families.sort();
    let mut by_col: [Vec<usize>; 4] = Default::default();
    for (slot, _, top) in families {
        by_col[slot].push(top);
        by_col[slot].extend(kids[top].iter().copied());
    }
    // The List does not keep a family together: each tab stands under its own state. A tab that is only unread (it rang or ended while the
    // person was away), in a family that has a card that asks or failed, is in the first tray with that family and is not counted there
    // (`calls`): it stands under what it does itself (a Manager at work under Running, a child that ended under Done), so that the first
    // heading holds what calls for the person and the number on it is the number of its rows. A tab alone that is unread calls, and stands
    // under the first heading as it does on the Board.
    let mut by_state: [Vec<usize>; 4] = Default::default();
    for &ix in by_col.iter().flatten() {
        let column = match tabs[ix].column {
            Column::NeedsInput if !calls[ix] => match tabs[ix].plain {
                Column::NeedsInput => Column::IdleDone,
                state => state,
            },
            column => column,
        };
        by_state[slot_of(column)].push(ix);
    }
    Laid { by_col, by_state, under, kids, own: tabs.iter().map(|placed| placed.column).collect(), calls, shown: (0..count).map(shown).collect() }
}

/// The rows (first, and one past the last) that show in a room `room` high when the grid is scrolled `top` down, with
/// rows of `row_h`: the ones that are even partly in view.
pub(super) fn visible_rows(top: f32, room: f32, row_h: f32, rows: usize) -> (usize, usize) {
    if rows == 0 || row_h <= 0.0 {
        return (0, 0);
    }
    let first = ((top.max(0.0) / row_h).floor() as usize).min(rows - 1);
    let last = (((top + room).max(0.0) / row_h).ceil() as usize).clamp(first + 1, rows);
    (first, last)
}

/// How the overview lays out the tabs: the grid of miniatures, or the four columns of the agent Kanban board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ViewMode {
    Grid,
    Board,
    /// The same cards as the Board, as dense rows under the same headings.
    List,
    /// How the last half hour went: a lane for each agent and a pill for each run along the time (`timeline`).
    Timeline,
}

impl ViewMode {
    /// Where the button of this way stands among the four that choose between them, in the order that they are drawn: the place of its
    /// stop of Tab in `Overview::modes`.
    fn button(self) -> usize {
        match self {
            ViewMode::Board => 0,
            ViewMode::List => 1,
            ViewMode::Grid => 2,
            ViewMode::Timeline => 3,
        }
    }

    /// Whether the tabs are told as an inbox (the Board, the List, the Timeline) and not as miniatures: what the inbox needs read
    /// for it, and the header over it (the button for a new task, what waits for the person, the choice of view).
    pub(super) fn inbox(self) -> bool {
        self != ViewMode::Grid
    }

    /// What the bar's button says it opens.
    pub(super) fn title(self) -> &'static str {
        match self {
            ViewMode::Grid => "Grid",
            ViewMode::Board => "Board",
            ViewMode::List => "List",
            ViewMode::Timeline => "Timeline",
        }
    }

    /// What a script's `describe` calls it.
    pub(super) fn word(self) -> &'static str {
        match self {
            ViewMode::Grid => "grid",
            ViewMode::Board => "board",
            ViewMode::List => "list",
            ViewMode::Timeline => "timeline",
        }
    }
}

/// The two ways into the overview. The bar has ONE button (the owner, 2026-10-20: two icons that led to the Board or the Grid were
/// one too many): it opens the form that was used last, the Board the first time, and puts the overview away from any form. Show All
/// Tabs (the key, the palette) still opens the Grid, one of the four forms the switch inside the window moves between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Door {
    /// Show All Tabs (the key, the palette): a live picture of every tab.
    AllTabs,
    /// The button of the bar: the form that was used last.
    Board,
}

/// What pressing a door does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pressed {
    /// Nothing is open: the overview opens in this view.
    Open(ViewMode),
    /// Another view is open: the overview goes over to this one and stays open, as the switch inside it does.
    Switch(ViewMode),
    /// The door's own view is the one that is open: it is put away.
    Close,
}

impl Door {
    /// The view this door opens: the Grid for Show All Tabs, and for the bar's button the form that was `last` used.
    pub(super) fn view(self, last: ViewMode) -> ViewMode {
        match self {
            Door::AllTabs => ViewMode::Grid,
            Door::Board => last,
        }
    }

    /// What pressing it does while `open` is the view on the screen (`None`: the overview is not open, or is on its way out). The bar's
    /// button puts the overview away from any of its forms; the key of Show All Tabs puts the Grid away and goes over to it from the rest.
    pub(super) fn pressed(self, open: Option<ViewMode>, last: ViewMode) -> Pressed {
        match (self, open) {
            (_, None) => Pressed::Open(self.view(last)),
            (Door::Board, Some(_)) => Pressed::Close,
            (Door::AllTabs, Some(ViewMode::Grid)) => Pressed::Close,
            (Door::AllTabs, Some(_)) => Pressed::Switch(ViewMode::Grid),
        }
    }

    /// Whether the button of this door is lit while `open` is the view on the screen: when pressing it puts the overview away.
    pub(super) fn lit(self, open: Option<ViewMode>) -> bool {
        match self {
            Door::Board => open.is_some(),
            Door::AllTabs => open == Some(ViewMode::Grid),
        }
    }
}

/// Which column of the agent Kanban board a tab belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Column {
    NeedsInput,
    Working,
    ReviewReady,
    IdleDone,
}

impl Column {
    pub(super) const ALL: [Column; 4] = [
        Column::NeedsInput,
        Column::Working,
        Column::ReviewReady,
        Column::IdleDone,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Column::NeedsInput => "Needs you",
            // An agent works and a process runs (`words_running`): the lane was the one place that said Running for an agent.
            Column::Working => crate::words_running::AGENTS_WORKING.working,
            Column::ReviewReady => "Review",
            Column::IdleDone => "Done",
        }
    }

    pub(super) fn probe_name(self) -> &'static str {
        match self {
            Column::NeedsInput => "overview-col-needs-input",
            Column::Working => "overview-col-working",
            Column::ReviewReady => "overview-col-review-ready",
            Column::IdleDone => "overview-col-idle-done",
        }
    }

    /// The name that a script knows the head of the column by: the word over the tray, which does not scroll with its cards.
    pub(super) fn head_name(self) -> &'static str {
        match self {
            Column::NeedsInput => "overview-head-needs-input",
            Column::Working => "overview-head-working",
            Column::ReviewReady => "overview-head-review-ready",
            Column::IdleDone => "overview-head-idle-done",
        }
    }
}

/// How a tab stands in the one order of agents (`activity::Stand`): as the pane of it that most wants a look does. A pane that rang or
/// finished while nobody looked (`attention`) is unread, whatever its agent says.
pub(super) fn stand_of(looks: &[rail::Look], attention: bool) -> crate::activity::Stand {
    use crate::activity::Stand;
    let stand = looks.iter().map(|look| Stand::of(look.state(), false)).min().unwrap_or(Stand::Draft);
    if attention { stand.min(Stand::Unread) } else { stand }
}

/// Places a tab into one of the four Kanban columns from its panes' agent looks, whether any pane asks for attention,
/// and how many uncommitted files its project has: what wants a look (it asks, it failed, it ended unseen) is in the first
/// column, then what runs, and then what rests, which is for review when an agent in it finished and its folder has changes.
/// Only an agent says it finished (`Look::Done`): a shell in a folder with changes did none of that work, and neither did an agent that
/// has not done a turn yet, so neither is ever for review (the number on the bar counted every shell of a folder with changes).
pub(super) fn classify_tab(looks: &[rail::Look], attention: bool, dirty_files: usize) -> Column {
    use crate::activity::Stand;
    match stand_of(looks, attention) {
        stand if stand.wants_a_look() => Column::NeedsInput,
        Stand::Running => Column::Working,
        _ if dirty_files > 0 && looks.contains(&rail::Look::Done) => Column::ReviewReady,
        _ => Column::IdleDone,
    }
}

/// What the Board button of the bar counts: how many tabs wait for the person (an agent asks, or failed) and how many have
/// work to look over (the agent is done and the folder has changes), so that the bar says without the Board being open
/// whether anything wants a person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Alerts {
    pub(super) asking: usize,
    pub(super) review: usize,
}

impl Alerts {
    /// The cards as the Board lays them: the ones that call for the person (`Laid::needs`, where the manager's own card and the panes of
    /// its family that did not ask are not one more for each of the ones that did), and the tabs that are for review by what they do
    /// themselves.
    pub(super) fn of(laid: &Laid) -> Alerts {
        Alerts { asking: laid.needs(), review: laid.own.iter().filter(|&&column| column == Column::ReviewReady).count() }
    }

    pub(super) fn total(self) -> usize {
        self.asking + self.review
    }

    /// Whether one of them is a question: that is a louder badge than work that waits to be looked at.
    pub(super) fn urgent(self) -> bool {
        self.asking > 0
    }

    /// The number on the badge: none when nothing waits, `99+` when it is a great many.
    pub(super) fn badge(self) -> Option<String> {
        (self.total() > 0).then(|| notify::badge_text(self.total()))
    }

    /// What the button says of them when it is rested on.
    pub(super) fn words(self) -> String {
        let asks = match self.asking {
            0 => None,
            1 => Some("1 tab needs you".to_string()),
            many => Some(format!("{many} tabs need you")),
        };
        let looks = (self.review > 0).then(|| format!("{} to review", self.review));
        match (asks, looks) {
            (None, None) => "Nothing waits for you".to_string(),
            (Some(asks), None) => asks,
            (None, Some(looks)) => looks,
            (Some(asks), Some(looks)) => format!("{asks}, {looks}"),
        }
    }
}

/// How plainly the close button of a card is drawn before the pointer is on it: the picked card shows it, and so does the card of a tab whose
/// programs ended, for closing it is the way out that the card offers. On every other card it is there, in its place, and not seen.
fn close_opacity(picked: bool, ended: bool) -> f32 {
    if picked || ended { 0.7 } else { 0.0 }
}

/// What a card says of a tab whose programs all ended (`Workspace::ended_of`).
pub(super) struct Ended {
    /// What became of it, in the words of the pane's head, with a capital.
    pub words: String,
    /// The pane in front, which a restart is for.
    pub pane: PaneId,
    /// A press can start its shell again: the shell ended, the server serves a restart and the link is up.
    pub restart: bool,
    /// It ended badly (a code other than 0, or the server went away): the words are in the colour of a failure.
    pub bad: bool,
}

/// What a pane of a card shows.
enum Show {
    Screen(thumb::Picture),
    Chat(Vec<thumb::Block>),
}

/// A pane's place in the picture of a card, and what is drawn there.
pub(super) struct Art {
    rect: Rect,
    show: Show,
    /// The program of the pane ended (or the server that held it went away): its picture is veiled, for it is no live screen (`b506`).
    ended: bool,
}

/// Builds the miniature art of one pane from its terminal.
pub(super) fn art_from_terminal(terminal: &Terminal, shows_chat: bool, rect: Rect, theme: Theme) -> Art {
    let show = match terminal.chat().filter(|_| shows_chat) {
        Some(log) => Show::Chat(thumb::blocks(&thumb::messages(&log.items), rect.w, rect.h)),
        None => {
            // The lock is held for the copy, and no longer.
            let screen = {
                let term = terminal.term.lock();
                thumb::Screen::of(&term, &theme.term)
            };
            Show::Screen(screen.picture(thumb::RUNS_PER_ROW))
        }
    };
    Art { rect, show, ended: terminal.exited.is_some() || terminal.lost }
}

/// The overview, while it is open.
pub(super) struct Overview {
    /// Whether the overview shows the miniature grid or the four-column Kanban board.
    mode: ViewMode,
    /// The card the keys are on: a tab's, or the one after them all, which makes a new tab.
    cursor: usize,
    /// The tab in front when it was last looked at: when another comes to the front from somewhere else, it is over.
    front: usize,
    /// The overview as a whole: the arrows, Return and Esc are heard here, and it is the first stop of Tab (the cards are walked by the
    /// arrows, one at a time, and not by Tab). The stops of the choice of view stand after it (`modes`).
    focus: FocusHandle,
    /// The four buttons of the choice of view, each a stop of Tab, in the order that they are drawn in (`ViewMode::button`).
    modes: [FocusHandle; 4],
    /// Whether a button of the choice of view had the keyboard in the last frame: the card that the arrows are on then shows no ring (the
    /// keyboard is in one place and so is its ring).
    on_a_button: Cell<bool>,
    scroll: ScrollHandle,
    /// How the cards lie, as the last frame worked it out: the arrows and the scrolling are by it.
    cols: usize,
    card_w: f32,
    room: f32,
    /// How wide the window was at the last frame (design points): the Board is taken sideways by it, when the keys walk into a tray
    /// that is out of sight.
    width: f32,
    /// What the last frame cost, for a script to see that a long list is not drawn whole and what a repaint takes: how
    /// many cards it drew, how many runs those were, how long the cards took to make, and how long to paint.
    drawn: Cell<usize>,
    runs: Cell<usize>,
    /// How many runs or blocks each card that was drawn was made of, by its place.
    marks: std::cell::RefCell<Vec<(usize, usize)>>,
    built: Cell<Duration>,
    painted: Rc<Cell<Duration>>,
    /// Makes the miniatures again every little while. It ends with the overview.
    _tick: Task<()>,
    /// When the miniature grid was last drawn, so the half-second tick repaints only if a visible pane printed since then.
    last_grid_frame: Cell<Instant>,
    /// When it was opened, and when it began to go (it stays, fading, for the moment that takes).
    opened: Instant,
    pub(super) closing: Option<Instant>,
    /// What the Board has going while it is open: what it reads for its cards, and what their buttons are doing.
    board: board::Board,
    /// How the trays of the Board and the rows of the List stand: which card the pointer is on, how far each is open, where each lay.
    inbox: trays::Inbox,
    /// What the Timeline remembers of its last frame: where the keys are on it, and what was drawn, for the keys and for a script.
    timeline: timeline::State,
}

impl Overview {
    /// Scrolls so that the card the keys are on is in view, with some room round it. How far the grid can go is worked
    /// out here from how the cards lie, and not asked of the scroll area, which does not know it until it has been laid
    /// out once: and the card of the tab in front has to be in view from the first frame, with forty tabs.
    fn reveal(&self, cards: usize) {
        let cols = self.cols.max(1);
        let card_h = self.card_w * PICTURE_RATIO + TITLE_HEIGHT;
        let row_h = card_h + CARD_GAP;
        let top = GRID_TOP + (self.cursor / cols) as f32 * row_h;
        let bottom = top + card_h;
        let seen = -f32::from(self.scroll.offset().y);
        let seen = if top - GRID_TOP < seen {
            top - GRID_TOP
        } else if bottom + FOOT_ROOM > seen + self.room {
            bottom + FOOT_ROOM - self.room
        } else {
            seen
        };
        let most = (GRID_TOP + cards.div_ceil(cols) as f32 * row_h - CARD_GAP + FOOT_ROOM - self.room).max(0.0);
        self.scroll.set_offset(point(px(0.0), px(-seen.clamp(0.0, most))));
    }

    /// Takes the Board sideways, in a window that shows only part of its row of lanes, so that the lane at `slot` is whole in sight: the
    /// keys came to a card there, and a card must not be half out of the window (`trays::seen_with_tray`).
    fn reveal_tray(&self, slot: usize) {
        if self.width <= 0.0 {
            return;
        }
        let now = self.scroll.offset();
        let seen = trays::seen_with_tray(self.width, slot, -crate::scale::design(f32::from(now.x)));
        self.scroll.set_offset(point(crate::scale::px(-seen), now.y));
    }

    /// Scrolls the lane at `slot` so that the span `top..bottom` of its content (the card the keys are on, open) is in sight with the air
    /// of a gap round it. How far the lane can go is worked out here from how its cards lie (`content_h` is how high they are with that
    /// card open), and not asked of the scroll area, which does not know it until it has been laid out once (`trays::seen_in_lane`).
    fn reveal_in_lane(&self, slot: usize, top: f32, bottom: f32, content_h: f32) {
        let well_h = content_h.min(trays::lane_cap(self.room));
        let handle = &self.inbox.lanes[slot];
        let now = handle.offset();
        let seen = trays::seen_in_lane(-crate::scale::design(f32::from(now.y)), top, bottom, well_h, content_h);
        handle.set_offset(point(now.x, crate::scale::px(-seen)));
    }
}

/// How a tab stands, as its card tells it: what its panes are doing, which pane that is about, and the mark and the word the
/// title shows for it.
struct Stand {
    /// The mark of the agent of the pane in front, ringed by how it stands.
    disc: Option<Div>,
    /// The word for what the tab's panes do, and its colours: what asks, else what failed, else what is at work.
    chip: Option<(&'static str, Hsla, Hsla)>,
    /// What the panes do, as that word says it, and the pane that does it.
    look: Option<rail::Look>,
    pane: Option<PaneId>,
    /// A pane asks the person something: the outline of the card says so.
    asks: bool,
    /// Every program of the tab ended (`ended_of`): the card's close button is not hidden, for it is the way out that the card offers.
    ended: bool,
}

impl Workspace {
    pub(super) fn on_show_all_tabs(&mut self, _: &ShowAllTabs, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ShowAllTabs, window, cx);
    }

    /// Show All Tabs, from the key and the palette (the bar has no button for it since its one door): the live pictures of every tab.
    /// The key that opens them puts them away too, and from any other form it goes over to them.
    pub(super) fn toggle_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.press_door(Door::AllTabs, window, cx);
    }

    /// The bar's one button: the overview in the form that was used last (the Board until another is chosen). The same button puts the
    /// overview away from any of its forms.
    pub(super) fn open_board(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.press_door(Door::Board, window, cx);
    }

    /// The view that is on the screen: none when the overview is closed or is fading away (a door pressed then opens its own).
    fn open_view(&self) -> Option<ViewMode> {
        self.overview.as_ref().filter(|overview| overview.closing.is_none()).map(|overview| overview.mode)
    }

    /// Whether the overview is open in the view of `door`: its button in the bar is lit while it is, and a press puts it away.
    pub(super) fn door_is_open(&self, door: Door) -> bool {
        door.lit(self.open_view())
    }

    fn press_door(&mut self, door: Door, window: &mut Window, cx: &mut Context<Self>) {
        match door.pressed(self.open_view(), self.overview_last) {
            Pressed::Open(mode) => self.open_overview_in(mode, window, cx),
            Pressed::Switch(mode) => self.set_overview_mode(mode, window, cx),
            Pressed::Close => self.close_overview(window, cx),
        }
    }

    /// The overview, open in `mode`.
    pub(super) fn open_overview_in(&mut self, mode: ViewMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.is_empty() {
            return;
        }
        self.overview_last = mode;
        let focus = cx.focus_handle().tab_stop(true);
        let modes = [(); 4].map(|_| cx.focus_handle().tab_stop(true));
        window.focus(&focus, cx);
        // The tick is the only thing that runs while it is open, and it goes with it.
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REPAINT_EVERY).await;
                let open = this.update(cx, |this, cx| {
                    let Some(overview) = this.overview.as_ref() else {
                        return false;
                    };
                    let changed = overview.mode == ViewMode::Grid && this.grid_visible_changed(overview, cx);
                    if overview_ticks(overview.mode, changed) {
                        cx.notify();
                    }
                    true
                });
                if !open.unwrap_or(false) {
                    break;
                }
            }
        });
        self.overview = Some(Overview {
            mode,
            cursor: self.active,
            front: self.active,
            focus,
            modes,
            on_a_button: Cell::new(false),
            scroll: ScrollHandle::new(),
            cols: 1,
            card_w: CARD_MIN,
            room: 0.0,
            width: 0.0,
            drawn: Cell::new(0),
            runs: Cell::new(0),
            marks: Default::default(),
            built: Cell::new(Duration::ZERO),
            painted: Rc::default(),
            _tick: tick,
            last_grid_frame: Cell::new(Instant::now()),
            opened: widgets::now(),
            closing: None,
            board: Default::default(),
            inbox: Default::default(),
            timeline: Default::default(),
        });
        cx.notify();
    }

    /// Whether any visible tab in the miniature grid has printed or changed its status since the last grid frame.
    fn grid_visible_changed(&self, overview: &Overview, cx: &gpui_kit::App) -> bool {
        let since = overview.last_grid_frame.get().elapsed();
        let cols = overview.cols.max(1);
        let card_h = overview.card_w * PICTURE_RATIO + TITLE_HEIGHT;
        let row_h = card_h + CARD_GAP;
        let count = self.tabs.len() + 1;
        let rows = count.div_ceil(cols);
        let top = -f32::from(overview.scroll.offset().y) - GRID_TOP;
        let (first, last) = visible_rows(top, overview.room, row_h, rows);
        (first * cols..(last * cols).min(self.tabs.len())).any(|ix| {
            self.float.panes(&self.tabs[ix]).into_iter().any(|id| {
                self.panes.get(&id).is_some_and(|pane| {
                    let terminal = pane.terminal.read(cx);
                    terminal.silent_for() <= since || terminal.status_quiet() <= since
                })
            })
        })
    }

    /// The overview is over: it goes in a moment, the veil and the cards fading, and at once where motion is not wanted.
    fn end_overview(&mut self, cx: &mut Context<Self>) {
        let Some(overview) = self.overview.as_mut() else {
            return;
        };
        if !widgets::moves() {
            self.overview = None;
        } else if overview.closing.is_none() {
            overview.closing = Some(widgets::now());
            // The frame that finds it gone is drawn though no animation asks for one.
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(EXIT + Duration::from_millis(40)).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
    }

    pub(super) fn close_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overview.as_ref().is_some_and(|overview| overview.closing.is_none()) {
            self.end_overview(cx);
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// The keyboard goes back into the overview, when one is open: what a form that came up over it does when it goes, so that the keys of the
    /// overview work at once and the frame that follows does not take the keyboard being in a pane for the person having moved on (the
    /// settling asks before each frame, so this is done in the same step that puts the form away). Whether there was one to go back to.
    pub(super) fn focus_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(overview) = self.overview.as_ref().filter(|overview| overview.closing.is_none()) else {
            return false;
        };
        let focus = overview.focus.clone();
        window.focus(&focus, cx);
        true
    }

    /// The tab that the overview is open over, while it is open and not on its way out: by its number, which does not change when tabs are put in.
    pub(super) fn overview_front(&self) -> Option<u64> {
        self.overview.as_ref().filter(|overview| overview.closing.is_none())?;
        self.tabs.get(self.active).map(|tab| tab.id)
    }

    /// A tab was opened (`open_tab`, which takes the front) while the overview is open, and the person is not to be taken to it: the tab that was
    /// in front (`front`, from `overview_front` before the opening) is brought back, whatever place it has now, the keys are on the card of the
    /// new tab, which is how it is found (the Board grows the card the keys are on, the grid rings it and scrolls to it), and the keyboard is the
    /// overview's again. False, and nothing changed, when there is no new tab, or the overview or the tab that was in front is gone.
    pub(super) fn stay_in_overview(&mut self, front: u64, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(opened) = self.tabs.get(self.active).map(|tab| tab.id).filter(|opened| *opened != front) else {
            return false;
        };
        let (Some(was), Some(at)) = (self.tabs.iter().position(|tab| tab.id == front), self.tabs.iter().position(|tab| tab.id == opened)) else {
            return false;
        };
        let cards = self.tabs.len() + 1;
        let Some(overview) = self.overview.as_mut().filter(|overview| overview.closing.is_none()) else {
            return false;
        };
        self.active = was;
        overview.front = was;
        overview.cursor = at;
        overview.inbox.keyed.set(true);
        if overview.mode == ViewMode::Grid {
            overview.reveal(cards);
        }
        let focus = overview.focus.clone();
        window.focus(&focus, cx);
        // What `open_tab` did for a tab that is in front, undone for the one that is: the visited order, the strip, the history it holds.
        self.goto.visit(front);
        self.scroll_to_tab(was);
        self.tune_history(cx);
        cx.notify();
        true
    }

    /// The overview is laid out another way, for as long as it is open, and the bar's door opens this form the next time. The keys stay in it.
    fn set_overview_mode(&mut self, mode: ViewMode, window: &mut Window, cx: &mut Context<Self>) {
        self.set_overview_mode_by(mode, false, window, cx);
    }

    /// The same, and `by_key`: it was pressed with Return or Space on its own stop of Tab, which keeps the keyboard (the next button of the
    /// choice is one Tab away), where a press of the mouse puts the keyboard in the overview itself, for the arrows.
    fn set_overview_mode_by(&mut self, mode: ViewMode, by_key: bool, window: &mut Window, cx: &mut Context<Self>) {
        let tabs = self.tabs.len();
        let Some(overview) = self.overview.as_mut() else {
            return;
        };
        self.overview_last = mode;
        if overview.mode != mode {
            // All four ways of telling the tabs share one scroll area, so the one that is picked would begin wherever the last was left (a
            // Board of two cards under a Grid that was scrolled to its fifth row shows nothing at all): each begins at its top.
            overview.scroll.set_offset(point(px(0.0), px(0.0)));
            for lane in &overview.inbox.lanes {
                lane.set_offset(point(px(0.0), px(0.0)));
            }
        }
        overview.mode = mode;
        if mode.inbox() {
            // The board has no card after the tabs for a new one.
            overview.cursor = overview.cursor.min(tabs.saturating_sub(1));
        }
        if !by_key {
            let focus = overview.focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// A card is taken: its tab comes to the front, or the "+" card makes a new one; and the overview is over.
    fn pick_card(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.end_overview(cx);
        if ix < self.tabs.len() {
            self.select_tab_at(ix, window, cx);
        } else {
            self.open_new_tab(window, cx);
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// The tab of a card is closed, and the overview stays, with the keyboard still in it.
    fn close_card(&mut self, ix: usize, repeated: bool, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        // A pinned tab asks first: the card stays until it is asked again (and not by the second click of a double click).
        let before = self.tabs.len();
        self.request_close_tab_with(ix, repeated, window, cx);
        if self.tabs.len() == before {
            return;
        }
        let (count, front) = (self.tabs.len(), self.active);
        let Some(overview) = self.overview.as_mut() else {
            return;
        };
        overview.front = front;
        if ix < overview.cursor {
            overview.cursor -= 1;
        }
        let max_cursor = match overview.mode {
            ViewMode::Grid => count,
            ViewMode::Board | ViewMode::List | ViewMode::Timeline => count.saturating_sub(1),
        };
        overview.cursor = overview.cursor.min(max_cursor);
        overview.reveal(count + 1);
        let focus = overview.focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The keys of the overview: the arrows move, Return takes the card, Escape puts it away.
    pub(super) fn overview_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some((mode, cursor)) = self
            .overview
            .as_ref()
            .filter(|overview| overview.closing.is_none())
            .map(|overview| (overview.mode, overview.cursor))
        else {
            return;
        };
        let way = match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                self.close_overview(window, cx);
                return;
            }
            // The arrows and Return belong to the overview itself: a button of the choice of view that has the keyboard is pressed by Return,
            // and it must not take the card that the arrows are on instead.
            _ if !self.overview.as_ref().is_some_and(|overview| overview.focus.is_focused(window)) => return,
            "enter" => {
                cx.stop_propagation();
                // The Timeline opens the pill the keys are on; where they are on none, it is what the others do.
                if mode == ViewMode::Timeline && self.timeline_enter(window, cx) {
                    return;
                }
                let at = match mode {
                    ViewMode::Grid => cursor,
                    ViewMode::Board | ViewMode::List | ViewMode::Timeline => cursor.min(self.tabs.len().saturating_sub(1)),
                };
                self.pick_card(at, window, cx);
                return;
            }
            "left" => Way::Left,
            "right" => Way::Right,
            "up" => Way::Up,
            "down" => Way::Down,
            // H, J, K and L go where the arrows go (`build96`, t6), bare: with Cmd, Ctrl or Alt held they are other keys (Cmd-H hides the app).
            // They are the overview's only while it has the keyboard: a field over it (the palette) has the letters.
            "h" if !event.keystroke.modifiers.modified() => Way::Left,
            "l" if !event.keystroke.modifiers.modified() => Way::Right,
            "k" if !event.keystroke.modifiers.modified() => Way::Up,
            "j" if !event.keystroke.modifiers.modified() => Way::Down,
            _ => return,
        };
        cx.stop_propagation();
        match mode {
            ViewMode::Grid => {
                let count = self.tabs.len() + 1;
                if let Some(overview) = self.overview.as_mut() {
                    overview.cursor = step(overview.cursor, count, overview.cols, way);
                    overview.reveal(count);
                }
            }
            ViewMode::Board | ViewMode::List => {
                let agents = self.agents(cx);
                let laid = self.board_layout(&agents, cx);
                // The List goes through its rows, each under its own state; the Board through its three lanes, a family whole: left and
                // right between the lanes, up and down inside one.
                let lanes = trays::lanes_of(&laid.by_col);
                let next = if mode == ViewMode::List { step_list(&laid.by_state, cursor, way) } else { step_board(&lanes, cursor, way) };
                // Where that card lies in its lane, for the lane to be scrolled to it (the Board only).
                let place = (mode == ViewMode::Board)
                    .then(|| self.overview.as_ref().and_then(|overview| self.lane_place(next, &lanes, &laid, &agents, overview.width, cx)))
                    .flatten();
                if let Some(overview) = self.overview.as_mut() {
                    overview.cursor = next;
                    // The keys have moved it: that card is the one that is open, where the pointer is on none.
                    overview.inbox.keyed.set(true);
                    // A window that shows only part of the Board brings the lane of that card into sight, and the lane brings the card.
                    if let Some((slot, top, bottom, content_h)) = place {
                        overview.reveal_tray(slot);
                        overview.reveal_in_lane(slot, top, bottom, content_h);
                    }
                    // The List is one page that scrolls: the row the keys came to is brought into sight, with its head when it is the first of
                    // its section (a row is 72 points and a few steps leave the window).
                    if mode == ViewMode::List {
                        let seen = (-crate::scale::design(f32::from(overview.scroll.offset().y))).max(0.0);
                        if let Some(to) = trays::list_reveal(&laid, next, seen, trays::list_view_h(overview.room)) {
                            overview.scroll.set_offset(point(px(0.0), crate::scale::px(-to)));
                        }
                    }
                }
            }
            ViewMode::Timeline => {
                if let Some(overview) = self.overview.as_ref() {
                    let next = step_timeline(&overview.timeline.centres(), overview.timeline.at.get(), way);
                    overview.timeline.at.set(Some(next));
                }
            }
        }
        cx.notify();
    }

    /// Looked at before each frame: whether it is to go on, and how the cards lie in the room there is.
    pub(super) fn overview_settle(&mut self, viewport: (f32, f32), window: &mut Window, cx: &mut Context<Self>) {
        let bar_h = self.bar_height();
        let Some(overview) = self.overview.as_mut() else {
            return;
        };
        let now = widgets::now();
        // One that is going stays for the moment that takes; nothing it looked at matters now.
        if let Some(since) = overview.closing {
            if now.saturating_duration_since(since) >= EXIT {
                self.overview = None;
            } else if !widgets::step_mode() {
                window.request_animation_frame();
            }
            return;
        }
        // The palette has the keyboard when it is open; the keyboard gone somewhere else, or another tab in front by
        // a click on the strip, means the person has moved on. A form of a task over the overview has the keyboard by right.
        let moved_on = overview_left(self.palette.is_some(), overview.front == self.active, overview.focus.contains_focused(window, cx), self.task.is_some());
        if moved_on {
            self.overview = None;
            if self.palette.is_none() {
                cx.notify();
            }
            return;
        }
        let (cols, card_w) = columns_for((viewport.0 - 2.0 * PANEL_PAD).max(1.0));
        let room = (viewport.1 - bar_h).max(0.0);
        let moved = (overview.cols, overview.card_w, overview.room) != (cols, card_w, room);
        (overview.cols, overview.card_w, overview.room) = (cols, card_w, room);
        overview.width = viewport.0;
        if !widgets::step_mode()
            && (is_moving(widgets::moves(), now.saturating_duration_since(overview.opened), None)
                || (overview.mode.inbox() && overview.inbox.moving(now)))
        {
            window.request_animation_frame();
        }
        let max_cursor = match overview.mode {
            ViewMode::Grid => self.tabs.len(),
            ViewMode::Board | ViewMode::List | ViewMode::Timeline => self.tabs.len().saturating_sub(1),
        };
        overview.cursor = overview.cursor.min(max_cursor);
        // The first frame, and a window that was made another size: the card the keys are on stays in view.
        if moved && overview.mode == ViewMode::Grid {
            overview.reveal(self.tabs.len() + 1);
        }
        // The Board reads, away from the window, what its cards say of the tabs' folders.
        self.board_keep(ship::branch::seen(window.is_visible()), cx);
    }

    /// The pictures of the panes of `tab` in a miniature of `picture`: the panes as they are split, a hairline between them (a tab with a zoomed
    /// pane is the picture of that one), and over them the floats, each in its corner (`build81`).
    pub(super) fn tab_arts(&self, tab: &Tab, picture: Rect, cx: &gpui_kit::App) -> Vec<Art> {
        let mut arts: Vec<Art> = tab.root.layout_zoomed(picture, 1.0, tab.zoomed).panes.into_iter().filter_map(|(id, rect)| self.art_of(id, rect, cx)).collect();
        arts.extend(self.float.miniatures(tab, picture).into_iter().filter_map(|(id, rect)| self.art_of(id, rect, cx)));
        arts
    }

    /// The picture a pane has in a card.
    fn art_of(&self, id: PaneId, rect: Rect, cx: &gpui_kit::App) -> Option<Art> {
        let pane = self.panes.get(&id)?;
        let terminal = pane.terminal.read(cx);
        Some(art_from_terminal(terminal, pane.shows_chat(), rect, self.theme))
    }

    /// What the panes of the tab at `ix` look like and whether one of them wants a look that its agent does not say (it rang, or its
    /// screen shows a question): what the one order of agents (`stand_of`) is made of.
    fn tab_looks(&self, ix: usize, agents: &[rail::Agent]) -> Option<(Vec<rail::Look>, bool)> {
        let tab = self.tabs.get(ix)?;
        let leaves = self.float.panes(tab);
        let looks: Vec<rail::Look> = self.badges(&leaves, agents).iter().map(|b| b.look).collect();
        let attention = leaves.iter().any(|id| {
            self.panes.get(id).is_some_and(|pane| pane.attention || pane.seen == Some(Seen::Asking))
        });
        Some((looks, attention))
    }

    /// What each tab is called on the Board, in the List and in the Timeline: the title that the tab strip says for it, and no second rule
    /// for names. Tabs of one name (three Threads of one agent are three `claude`) are told apart by what each was asked, as the strip
    /// tells them, so a tab does not have one name in the strip and another on its card.
    pub(super) fn tab_titles(&self, agents: &[rail::Agent], cx: &gpui_kit::App) -> Vec<String> {
        self.strip_tab_words(agents, cx).1.into_iter().map(tabs::title_for_card).collect()
    }

    /// Which Kanban column the tab at `ix` belongs to.
    fn tab_column(&self, ix: usize, agents: &[rail::Agent], cx: &gpui_kit::App) -> Column {
        let Some((looks, attention)) = self.tab_looks(ix, agents) else {
            return Column::IdleDone;
        };
        self.column_of(ix, &looks, attention, cx)
    }

    /// Which Kanban column the tab at `ix` belongs to, from what its panes look like (`tab_looks`), what its folder holds and where its
    /// pull request stands (`placing::place`).
    fn column_of(&self, ix: usize, looks: &[rail::Look], attention: bool, cx: &gpui_kit::App) -> Column {
        let found = self.tab_facts(ix, cx);
        placing::place(looks, attention, self.dirty_files_in(ix, &found), self.board_pr_of(ix, &found).as_ref())
    }

    /// How many uncommitted files the folder of the tab at `ix` has, which is what makes an agent that finished one for review, given what
    /// the tab's facts say of it (`found`).
    fn dirty_files_in(&self, ix: usize, found: &crate::facts::Facts) -> usize {
        let mut dirty = found.branch.as_ref().map_or(0, |b| b.dirty as usize);
        if dirty == 0
            && let Some(worktree) = self.tabs.get(ix).and_then(|tab| self.tab_project(tab)).map(|found| found.worktree())
            && self.files.following.as_deref() == Some(worktree)
        {
            dirty = self.files.card.ship.read.as_ref().map_or(0, |s| s.status.files.len());
        }
        dirty
    }

    /// What waits for the person among the tabs, counted as the Board's cards lie: the number on the bar's button.
    pub(super) fn board_alerts(&self, agents: &[rail::Agent], cx: &gpui_kit::App) -> Alerts {
        Alerts::of(&self.board_layout(agents, cx))
    }

    /// How the cards lie: into the four Kanban board columns (`NeedsInput`, `Working`, `ReviewReady`, `IdleDone`), with the family of an
    /// agent that began other tabs together under its head (`lay_out`).
    fn board_layout(&self, agents: &[rail::Agent], cx: &gpui_kit::App) -> Laid {
        let panes: Vec<Vec<PaneId>> = self.tabs.iter().map(|tab| self.float.panes(tab)).collect();
        let heads = heads_of(&panes, |pane| self.session.parent_pane(pane));
        let placed: Vec<Placed> = (0..self.tabs.len())
            .map(|ix| match self.tab_looks(ix, agents) {
                // A tab of plain shells is no card (S3-12): what it looks like and what its folder holds are not read for it.
                Some(_) if !self.tab_has_agent(ix, agents, cx) => Placed {
                    column: Column::IdleDone,
                    plain: Column::IdleDone,
                    stand: crate::activity::Stand::Draft,
                    head: None,
                    shell: true,
                },
                Some((looks, attention)) => {
                    let found = self.tab_facts(ix, cx);
                    let (dirty, pr) = (self.dirty_files_in(ix, &found), self.board_pr_of(ix, &found));
                    Placed {
                        column: placing::place(&looks, attention, dirty, pr.as_ref()),
                        plain: placing::place(&looks, false, dirty, pr.as_ref()),
                        stand: stand_of(&looks, attention),
                        head: heads[ix],
                        shell: false,
                    }
                }
                None => Placed { column: Column::IdleDone, plain: Column::IdleDone, stand: crate::activity::Stand::Draft, head: None, shell: true },
            })
            .collect();
        lay_out(&placed)
    }

    /// Whether the tab at `ix` has an agent in it, which is what gives it a card on the Board and a row in the List (S3-12: the owner chose
    /// agents only there; a plain shell stays in the strip, the sidebar and the Grid). An agent is what `agents()` says it is, so a Terminal
    /// that runs one (its hooks, the process poll, the words on its screen) has a card for as long as it does. A few panes are an agent's
    /// that `agents()` does not list for the moment (`pane_unlisted_agent`) and keep their card.
    pub(super) fn tab_has_agent(&self, ix: usize, agents: &[rail::Agent], cx: &gpui_kit::App) -> bool {
        let Some(tab) = self.tabs.get(ix) else {
            return false;
        };
        self.float.panes(tab).into_iter().any(|id| {
            let key = (self.machine.clone(), id);
            agents.iter().any(|agent| agent.key == key) || self.pane_unlisted_agent(id, cx)
        })
    }

    /// Whether the pane `id` is an agent's though `agents()` does not list it: it was started as one and the process poll has not yet
    /// found the program (the card of a task that was just started is on the Board at once, not a second after), it is mid-switch between
    /// its Thread and its Terminal (it wears a shell's look for that while), or its program ended or its computer was lost and it had been
    /// one (the card of an agent that finished and left, the one to review, does not vanish with its process). The last is the test that
    /// `agents()` makes of a live pane, made of what the pane kept.
    fn pane_unlisted_agent(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        let Some(pane) = self.panes.get(&id) else {
            return false;
        };
        if pane.held().is_some() {
            return true;
        }
        let terminal = pane.terminal.read(cx);
        let program = |command: &str| command.split_whitespace().next().map(|word| word.rsplit('/').next().unwrap_or(word).to_string());
        let started = terminal.initial_command().and_then(program).is_some_and(|program| self.is_agent(&program));
        started
            || ((terminal.exited.is_some() || terminal.lost)
                && (terminal.chat().is_some()
                    || pane.shows_chat()
                    || terminal.is_tsp_active()
                    || terminal.status.is_some()
                    || terminal.process.as_deref().is_some_and(|process| self.is_agent(process))))
    }

    /// The whole overview: the panel over the panes, with the grid of cards or the four-column Kanban board in it.
    pub(super) fn render_overview(&self, viewport: (f32, f32), window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Some(overview) = self.overview.as_ref() else {
            return div().into_any_element();
        };
        let theme = self.theme;
        let mode = overview.mode;
        let (cols, card_w) = (overview.cols, overview.card_w);
        let card_h = card_w * PICTURE_RATIO + TITLE_HEIGHT;
        let row_h = card_h + CARD_GAP;
        let count = self.tabs.len() + 1;
        let rows = count.div_ceil(cols);
        let bar_h = self.bar_height();
        let room = (viewport.1 - bar_h).max(0.0);
        // The rows start under the pill of the modes.
        let top = -f32::from(overview.scroll.offset().y) - GRID_TOP;
        let (first, last) = visible_rows(top, room, row_h, rows);
        let began = widgets::now();
        let on = widgets::moves();
        let (entered, leaving) = (
            began.saturating_duration_since(overview.opened),
            overview.closing.map(|since| began.saturating_duration_since(since)),
        );
        let veil = veil_way(on, entered, leaving);
        overview.runs.set(0);
        overview.marks.borrow_mut().clear();
        overview.painted.set(Duration::ZERO);
        overview.on_a_button.set(overview.modes.iter().any(|stop| stop.is_focused(window)));
        let agents = self.agents(cx);
        let (heads, body) = match mode {
            ViewMode::Grid => {
                overview.last_grid_frame.set(Instant::now());
                let mut drawn = 0;
                let mut lines: Vec<gpui_kit::AnyElement> = Vec::new();
                for row in first..last {
                    let cards: Vec<gpui_kit::AnyElement> = (row * cols..((row + 1) * cols).min(count))
                        .map(|ix| {
                            drawn += 1;
                            // A card that is on its way is a little smaller than its place, and clearer as it comes.
                            let way = card_way(on, entered, leaving, ix);
                            let size = widgets::scaled(1.0, ENTER_FROM, way);
                            let card = if ix < self.tabs.len() {
                                self.overview_card(ix, card_w * size, overview, &agents, cx)
                            } else {
                                self.new_card(card_w * size, card_h * size, overview.cursor == ix, cx)
                            };
                            if way >= 1.0 {
                                return card;
                            }
                            let opacity = widgets::settle(way);
                            crate::probe::with_opacity(
                                opacity,
                                (0.0, 0.0),
                                div()
                                    .w(px(card_w))
                                    .h(px(card_h))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .opacity(opacity)
                                    .child(card),
                            )
                        })
                        .collect();
                    lines.push(div().h(px(row_h)).flex_none().flex().gap(px(CARD_GAP)).children(cards).into_any_element());
                }
                overview.drawn.set(drawn);
                let grid = div()
                    .w(px(cols as f32 * card_w + (cols - 1) as f32 * CARD_GAP))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .child(div().h(px(first as f32 * row_h)).flex_none())
                    .children(lines)
                    .child(div().h(px((rows - last) as f32 * row_h)).flex_none());
                (None, div().w_full().flex().justify_center().pt(px(GRID_TOP)).pb(px(FOOT_ROOM)).child(grid).into_any_element())
            }
            ViewMode::Board | ViewMode::List => self.render_inbox(viewport, overview, &agents, cx),
            ViewMode::Timeline => (None, self.render_timeline(viewport, overview, &agents, window, cx)),
        };
        // A card that has just begun to grow or to fly was given its time in the pass above, and the settling before the frame could not
        // know it: the next frame is asked for here, until nothing is on its way.
        let after = widgets::now();
        if !widgets::step_mode() && mode.inbox() && overview.inbox.moving(after) {
            window.request_animation_frame();
        }
        overview.built.set(after.saturating_duration_since(began));
        // The Board in a window that cannot hold its three lanes goes sideways, and says so with a bar at its foot. Its lanes scroll up
        // and down by themselves (`trays::lane_cap` keeps each in the room there is), so its page goes sideways only; any other way of
        // telling the tabs is one page that scrolls up and down.
        let sideways = mode == ViewMode::Board && trays::most_sideways(viewport.0) > 0.0;
        let area = div()
            .id("overview-scroll")
            .size_full()
            .when(mode == ViewMode::Board, |area| area.overflow_y_hidden())
            .when(mode != ViewMode::Board, |area| area.overflow_y_scroll())
            .when(sideways, |area| area.overflow_x_scroll())
            .track_scroll(&overview.scroll)
            .child(body);
        let area = if sideways { widgets::scrolling_both(area, &overview.scroll) } else { widgets::scrolling(area, &overview.scroll) };
        let inbox = mode.inbox();
        let modes = self.overview_modes(mode, cx);
        let content = if inbox {
            // The header is a line of its own over the trays, and what scrolls goes under it, and under the heads of the Board's columns.
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(self.inbox_header(viewport.0, &agents, modes, &overview.inbox, cx))
                .children(heads)
                .child(area)
        } else {
            div()
                .size_full()
                .relative()
                .flex()
                .flex_col()
                .child(area)
                // The pill is in the line that the header of the Board has, at its end, and what scrolls goes under it.
                .child(crate::probe::with_opacity(
                    veil,
                    (0.0, 0.0),
                    trays::head_line(viewport.0, div().justify_end().child(modes)).absolute().top_0().left_0().opacity(veil),
                ))
        };
        let root = div()
            .id("overview")
            // Tab walks the overview and goes round: its own stop, then the four buttons of the choice of view, and back. It must not
            // leave it for the panes under the ground (the keys that it hears then would close it, and the stops there are not in sight).
            .focus_trap("overview-trap", &overview.focus)
            .absolute()
            .top(px(bar_h))
            .left_0()
            .w(px(viewport.0))
            .h(px(room))
            // One that is going lets what is under it be reached.
            .when(leaving.is_none(), |this| this.occlude())
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.overview_key(event, window, cx)));
        let root = if inbox {
            // The Board and the List stand on the ground of the window, and nothing of the panes shows through.
            root.bg(design::fill(&theme, Tone::Ground)).opacity(veil)
        } else {
            // The panes stay under it, so that the panel can fade in over them and out again; once it is whole nothing of them shows,
            // not in the gaps and not above the cards (it was a shade at 95 percent, and the shade was the pane's head and first line).
            let ground = grid_ground(&theme);
            root.bg(Hsla { a: ground.a * veil, ..ground })
        };
        if inbox {
            crate::probe::with_opacity(veil, (0.0, 0.0), root.child(content))
        } else {
            root.child(content).into_any_element()
        }
    }

    /// The choice of how the tabs are told: a track with a raised pill on what is chosen.
    fn overview_modes(&self, mode: ViewMode, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let stops = self.overview.as_ref().map(|overview| overview.modes.clone());
        let choice = |target: ViewMode, label: &'static str, name: &'static str, cx: &mut Context<Self>| {
            let segment = controls::segment(name, label, mode == target, theme)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.set_overview_mode_by(target, event.is_keyboard(), window, cx);
                }));
            // A button of Tab, with a ring where the keyboard is on it: the choice was a thing for the mouse only.
            let segment = match stops.as_ref() {
                Some(stops) => controls::key_stop(segment, &stops[target.button()], name, &theme),
                None => segment,
            };
            probe::named(segment, move || name.to_string())
        };
        controls::segmented(theme)
            .child(choice(ViewMode::Board, "Board", "overview-board", cx))
            .child(choice(ViewMode::List, "List", "overview-list", cx))
            .child(choice(ViewMode::Grid, "Grid", "overview-grid", cx))
            .child(choice(ViewMode::Timeline, "Timeline", "overview-timeline", cx))
    }

    /// What marks the card the keys are on: the ring of the keyboard, over the card, taking no room. A card that asks is told by the word
    /// on it and not by a line round it.
    fn card_outline(&self, picked: bool) -> Div {
        let theme = self.theme;
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .rounded(px(CARD_CORNER))
            .when(picked, |ring| ring.shadow(design::focus_ring(&theme)))
    }

    /// How the tab at `ix` stands, as the list of tabs puts it: what asks, else what failed, else what is at work. Both the card
    /// of the grid and the card of the board tell it in their title.
    fn card_stand(&self, ix: usize, agents: &[rail::Agent]) -> Stand {
        let theme = self.theme;
        let tab = &self.tabs[ix];
        let mut badges = self.badges(&self.float.panes(tab), agents);
        badges.sort_by_key(|badge| badge.pane != tab.focused);
        // What it asks, then what failed, then what is at work, as every list of agents puts them (`activity::rank`); of two alike the
        // pane in front, which the badges begin with. A failure that was seen is still what the card says (`trays::card_looks`).
        let looks: Vec<(PaneId, rail::Look)> = badges.iter().map(|badge| (badge.pane, badge.look)).collect();
        let stands = trays::card_looks(&looks, self.failed_pane(ix, agents));
        let look = stands.map(|(look, _)| look);
        let chip = look.map(|look| match look {
            rail::Look::Waiting => (look.word(), theme.warn, mix(design::fill(&theme, Tone::Raised), theme.waiting, 0.2)),
            rail::Look::Error => (look.word(), theme.danger, mix(design::fill(&theme, Tone::Raised), theme.danger, 0.16)),
            // accent: owed — the chip that says how an agent stands (B6)
            _ => (look.word(), theme.accent, mix(design::fill(&theme, Tone::Raised), theme.accent, 0.16)),
        });
        // The tile has no ring: where the agent stands is said by the place of the card and by the words at its foot.
        // The first is the pane in front of the tab, and its colour shows as the rule of `tab_icon_colour` says for it.
        let colour = self.tab_in_colour(ix, true);
        let disc = if mark::stacked() {
            // The raised tile (`build147`, t3): the mark of a tab of several panes is the strip's stack of cards, and the colour of each card follows the rule
            // for its own pane (the one in front is the keyboard's).
            let behind = self.tab_in_colour(ix, false);
            (!badges.is_empty()).then(|| {
                let cards = mark::stack::stack(mark::stack::STRIP, badges.len(), |slot| match badges.get(slot.depth) {
                    Some(badge) => widgets::brand_card_in(slot.place, badge.tint, badge.face.clone(), None, if slot.depth == 0 { colour } else { behind }, theme).into_any_element(),
                    None => div().into_any_element(),
                });
                // The stack has a name of its own: its box is as wide as the cards it holds, and a test reads how many (`stack_count_tests`, A621).
                let cards = probe::named(cards, move || format!("overview-stack-{ix}"));
                // The `+N` for the panes that the cards do not stand for, after the stack as the strip says it (`tab_stack::more_label`, b992); a tab of three or fewer has none.
                match mark::stack::more_words(badges.len()) {
                    Some(words) => div()
                        .flex()
                        .items_center()
                        .gap(px(controls::XS))
                        .child(cards)
                        .child(probe::named(super::tab_stack::more_label(words, theme), move || format!("overview-more-{ix}"))),
                    None => cards,
                }
            })
        } else {
            badges.into_iter().next().map(|badge| widgets::brand_tile_in(20.0, design::R_SMALL, badge.tint, badge.face, None, colour, theme))
        };
        Stand { disc, chip, look, pane: stands.map(|(_, pane)| pane), asks: look == Some(rail::Look::Waiting), ended: false }
    }

    /// The title of a card: the mark of the pane in front, the name of the tab and its folder, how it stands, and a button to
    /// close it. It is the same on the card of the grid and on the card of the board.
    fn card_title(
        &self,
        ix: usize,
        picked: bool,
        group: SharedString,
        label: (String, Option<String>),
        stand: Stand,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = self.theme;
        let (name, folder) = label;
        let Stand { disc, chip, ended, .. } = stand;
        let close_group = SharedString::from(format!("{group}-close"));
        div()
            .h(px(TITLE_HEIGHT))
            .flex_none()
            .pl(px(9.0))
            .pr(px(5.0))
            .flex()
            .items_center()
            .gap(px(7.0))
            .children(disc)
            // The name and its folder are one line in one size (`name_and_rest`): the folder was 11 points beside a name of 12.5 and stood
            // on a line of its own, 0.6 points off.
            .child(
                super::name_and_rest::name_and_rest(
                    12.5,
                    6.0,
                    (SharedString::from(name), theme.text, gpui_kit::FontWeight::MEDIUM),
                    folder.map(|folder| (SharedString::from(folder), theme.text_faint)),
                    ("overview-title", ix),
                )
                .flex_1(),
            )
            .when_some(chip, |this, (word, colour, fill)| {
                this.child(
                    div()
                        .flex_none()
                        .px(px(7.0))
                        .py(px(1.0))
                        .rounded_full()
                        .bg(fill)
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(colour)
                        .child(word),
                )
            })
            // Drawn 18 points and found in 24 (`controls::hit_box`): the fills of the pointer are the drawn circle's, by the box's own group.
            .child(probe::named(
                controls::hit_box(("overview-close", ix), (18.0, 18.0))
                    .group(close_group.clone())
                    .opacity(close_opacity(picked, ended))
                    .group_hover(group, |style| style.opacity(0.9))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.close_card(ix, event.click_count() > 1, window, cx);
                    }))
                    .child(
                        div()
                            .id(("overview-close-face", ix))
                            .size(px(18.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .group_hover(close_group.clone(), |style| style.bg(theme.pill_hover))
                            .group_active(close_group, |style| style.bg(crate::design::press(&theme)))
                            .child(glyph(assets::CLOSE, controls::ICON_SMALL, theme.text_dim)),
                    ),
                move || format!("overview-close-{ix}"),
            ))
    }

    /// What became of the tab if every program in it ended (a shell that exited, a pane whose server went away): none for a tab where one still
    /// runs, and for one that has no panes. The words are the pane's own, those of the line in its head (`pane_view::ended_words`), said for the
    /// pane in front, so that the card and the pane tell one story.
    pub(super) fn ended_of(&self, tab: &Tab, cx: &gpui_kit::App) -> Option<Ended> {
        let panes = self.float.panes(tab);
        let dead = |id: &PaneId| {
            self.panes.get(id).is_some_and(|pane| {
                let terminal = pane.terminal.read(cx);
                terminal.exited.is_some() || terminal.lost
            })
        };
        if panes.is_empty() || !panes.iter().all(dead) {
            return None;
        }
        let front = if panes.contains(&tab.focused) { tab.focused } else { panes[0] };
        let terminal = self.panes.get(&front)?.terminal.read(cx);
        let words = super::pane_view::ended_words(terminal.exited, terminal.lost, false, false)?;
        let mut letters = words.chars();
        let words: String = letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default();
        Some(Ended {
            words,
            pane: front,
            restart: terminal.exited.is_some() && !terminal.lost && self.restart_not_now(front, cx).is_none(),
            bad: terminal.lost || terminal.exited != Some(0),
        })
    }

    /// What a card says over the veiled picture of a tab whose programs ended: what happened, and one press to start the shell again where that
    /// can be done. The way out is the card's close button, which is not hidden on such a card.
    fn ended_overlay(&self, ix: usize, ended: &Ended, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        // What failed is said in the colour of a failure, what ended quietly in the quiet one; both stand on a fill, as the facts line does.
        let tone = if ended.bad { theme.danger } else { theme.text_dim };
        let restart = ended.restart.then(|| {
            let pane = ended.pane;
            probe::named(
                controls::chip(("overview-restart", ix), "Restart", theme)
                    .on(Tone::Raised)
                    .bright(true)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.restart_shell(pane, false, cx);
                    })),
                move || format!("overview-restart-{ix}"),
            )
        });
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .px(px(10.0))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .child(probe::named(
                div()
                    // The longest words (the server went away) are wider than the least card leaves, so they wrap inside it and are never cut.
                    .max_w_full()
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded(px(design::R_SMALL))
                    .tone(&theme, Tone::Raised)
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(tone)
                    .text_center()
                    .child(SharedString::from(ended.words.clone())),
                move || format!("overview-ended-{ix}"),
            ))
            .children(restart)
            .into_any_element()
    }

    /// The card of the tab at `ix`: the miniature of its panes, and under it the mark, the title, how it stands, and a
    /// button to close it.
    fn overview_card(&self, ix: usize, card_w: f32, overview: &Overview, agents: &[rail::Agent], cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let picked = overview.cursor == ix && !overview.on_a_button.get();
        let tab = &self.tabs[ix];
        // A tab of another Computer says which, in the quiet words after its name (`trays::host_label`).
        let label = trays::host_label(self.tab_label(ix, cx), self.card_host());
        let caption = self.facts_caption(ix, card_w, cx);
        let picture_h = card_w * PICTURE_RATIO;
        let arts = self.tab_arts(tab, Rect::new(0.0, 0.0, card_w, picture_h), cx);
        let made: usize = arts
            .iter()
            .map(|art| match &art.show {
                Show::Screen(picture) => picture.runs(),
                Show::Chat(blocks) => blocks.len(),
            })
            .sum();
        overview.runs.set(overview.runs.get() + made);
        overview.marks.borrow_mut().push((ix, made));
        let ended = self.ended_of(tab, cx);
        let mut stand = self.card_stand(ix, agents);
        stand.ended = ended.is_some();
        let group = SharedString::from(format!("overview-{ix}"));
        let ground = to_hsla(theme.term.bg);
        let card = div()
            .id(("overview-card", ix))
            .group(group.clone())
            .relative()
            .w(px(card_w))
            .h(px(picture_h + TITLE_HEIGHT))
            .flex_none()
            .flex()
            .flex_col()
            .rounded(px(CARD_CORNER))
            .overflow_hidden()
            .tone(&theme, Tone::Raised)
            .when(picked, |card| card.selected_tone(&theme, Tone::Raised))
            .cursor_pointer()
            .hover_tone(&theme, Tone::Raised)
            // What is on a card is not "anywhere else".
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.pick_card(ix, window, cx)))
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.close_card(ix, event.click_count > 1, window, cx);
                }),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(picture_h))
                    .flex_none()
                    // The card's corners are round and an overflow that is hidden is clipped square: the picture is
                    // round at the top itself, or its corners would stand out of the card's.
                    .rounded_t(px(CARD_CORNER))
                    .bg(ground)
                    .child(thumbnail(arts, theme, overview.painted.clone()))
                    // What became of a tab whose programs ended, and the way back, over its veiled picture (`ended_of`).
                    .when_some(ended, |this, ended| this.child(self.ended_overlay(ix, &ended, cx)))
                    // Its branch and its last message, on the bottom of the picture, where a prompt waits.
                    .when(!caption.is_empty(), |this| {
                        this.child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom_0()
                                .px(px(9.0))
                                .py(px(3.0))
                                .bg(design::fill(&theme, Tone::Raised))
                                .child(super::tab_facts::facts_line(caption, theme, 11.0)),
                        )
                    }),
            )
            .child(self.card_title(ix, picked, group, label, stand, cx))
            .child(self.card_outline(picked));
        let card = probe::named(card, move || format!("overview-card-{ix}"));
        probe::named(card, move || format!("overview-tab-{ix}")).into_any_element()
    }

    /// The card after the others: a click on it makes a new tab.
    fn new_card(&self, card_w: f32, card_h: f32, picked: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let card = div()
            .id("overview-new-card")
            .relative()
            .w(px(card_w))
            .h(px(card_h))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .rounded(px(CARD_CORNER))
            .cursor_pointer()
            // Solid: what is under the panel must not show through a card.
            .tone(&theme, Tone::Sunken)
            .hover_tone(&theme, Tone::Sunken)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                let at = this.tabs.len();
                this.pick_card(at, window, cx);
            }))
            .child(glyph(assets::PLUS, controls::ICON_LARGE, theme.text_dim))
            .child(div().text_size(px(12.0)).text_color(theme.text_dim).child("New tab"))
            .child(self.card_outline(picked));
        probe::named(card, || "overview-new".to_string()).into_any_element()
    }

    /// What the overview says of itself, for a script: whether it is open, how the cards lie, where the keys are, how
    /// many cards were drawn, and a line for each card.
    pub(super) fn overview_describe(&self, out: &mut String, cx: &gpui_kit::App) {
        let Some(overview) = &self.overview else {
            return;
        };
        out.push_str(&format!(
            "overview: open, {} tabs, {} to a row, cards {:.0} wide, on {}, drawn {}\n",
            self.tabs.len(),
            overview.cols,
            overview.card_w,
            if overview.cursor < self.tabs.len() { format!("card {}", overview.cursor) } else { "the new card".to_string() },
            overview.drawn.get(),
        ));
        // On a line of its own: the line above is read by scripts that match what is in it.
        out.push_str(&format!("overview view: {}\n", overview.mode.word()));
        out.push_str(&format!(
            "overview cost: {} runs, made in {:.2} ms, painted in {:.2} ms\n",
            overview.runs.get(),
            overview.built.get().as_secs_f64() * 1000.0,
            overview.painted.get().as_secs_f64() * 1000.0,
        ));
        let agents = self.agents(cx);
        // What the cards of the Board and the List and the lanes of the Timeline call each tab: the title that the strip says for it.
        let titles = overview.mode.inbox().then(|| self.tab_titles(&agents, cx));
        // How the Board and the List lie: the tabs of each tray in the order they are drawn, a family together, its head first.
        let laid = overview.mode.inbox().then(|| self.board_layout(&agents, cx));
        if let Some(laid) = &laid {
            // The List says its rows under the three heads of the Board's lanes, each row under the lane of its own state (a family where
            // its members share one and not together), the Board its three lanes with a family whole: the tabs to look over are the first
            // of the lane of what is done. The Grid and the Timeline have no heads of their own and say the four trays.
            let listed = overview.mode == ViewMode::List;
            let lanes = trays::lanes_of(&laid.by_col);
            let rows = trays::lanes_of(&laid.by_state);
            let trays: Vec<String> = if overview.mode != ViewMode::Board && !listed {
                Column::ALL.iter().enumerate().map(|(slot, column)| format!("{} {:?}", column.label(), &laid.by_col[slot])).collect()
            } else {
                let by = if listed { &rows } else { &lanes };
                by.iter().enumerate().map(|(slot, members)| format!("{} {:?}", trays::lane_column(slot).label(), members)).collect()
            };
            out.push_str(&format!("overview trays: {}\n", trays.join(" | ")));
            // What the heads over the trays say of them, and what the hint over the Board's button and the number on it say of the cards
            // that call for the person.
            let heads: Vec<String> = if listed {
                // The first head counts the rows that call for the person (`Laid::list_head`), the others all of theirs.
                (0..trays::LANES)
                    .map(|slot| head_as_drawn(trays::lane_column(slot), if slot == 0 { laid.list_head(0) } else { rows[slot].len() }, rows[slot].len()))
                    .collect()
            } else if overview.mode != ViewMode::Board {
                Column::ALL.iter().enumerate().map(|(slot, column)| head_as_drawn(*column, laid.head(slot), laid.by_col[slot].len())).collect()
            } else {
                (0..trays::LANES)
                    .map(|slot| {
                        let (number, cards) = trays::lane_count(laid, slot);
                        head_as_drawn(trays::lane_column(slot), number, cards)
                    })
                    .collect()
            };
            out.push_str(&format!("overview heads: {}\n", heads.join(" | ")));
            let alerts = Alerts::of(laid);
            out.push_str(&format!("overview hint: {} (badge {})\n", alerts.words(), alerts.badge().unwrap_or_else(|| "none".to_string())));
            // A Board or a List with no card at all (no agent in any tab) says it in each tray, in the words of an empty tray.
            if matches!(overview.mode, ViewMode::Board | ViewMode::List) && laid.cards() == 0 {
                let words: Vec<&str> = (0..trays::LANES).map(|slot| trays::empty_line(trays::lane_column(slot))).collect();
                out.push_str(&format!("overview empty: {}\n", words.join(" | ")));
            }
            // A lane of the Board with no card, while the others have some, says its one line too, as it is drawn (a line of its own: the one
            // above is for a Board with no card at all).
            if overview.mode == ViewMode::Board && laid.cards() > 0 {
                let words: Vec<String> = lanes
                    .iter()
                    .enumerate()
                    .filter(|(_, members)| members.is_empty())
                    .map(|(slot, _)| format!("{}: {}", trays::lane_column(slot).label(), trays::empty_line(trays::lane_column(slot))))
                    .collect();
                if !words.is_empty() {
                    out.push_str(&format!("overview lane words: {}\n", words.join(" | ")));
                }
            }
            // What the line over the trays drew of it in the last frame: the form that its room was wide enough for, or none.
            out.push_str(&format!("overview head hint: {}\n", overview.inbox.hint.borrow().describe()));
        }
        for ix in 0..self.tabs.len() {
            // A tab of plain shells has no card on the Board and no row in the List (S3-12): nothing is said of it there.
            if matches!(overview.mode, ViewMode::Board | ViewMode::List) && laid.as_ref().is_some_and(|laid| !laid.shows(ix)) {
                continue;
            }
            // How the card stands, as its title and its foot say it: a failure that the person has seen is still `Failed`.
            let word = self.card_stand(ix, &agents).look.map(|look| format!(" [{}]", look.word())).unwrap_or_default();
            let marks = overview
                .marks
                .borrow()
                .iter()
                .find(|(card, _)| *card == ix)
                .map(|(_, made)| format!(" ({made} marks)"))
                .unwrap_or_default();
            let title = titles.as_ref().map_or_else(|| self.tab_label(ix, cx).0, |titles| titles[ix].clone());
            // The card of the Board and the row of the List are titled by what their agent was asked (`card_title_for`): the title that is
            // drawn is the one that is said.
            let title = match overview.mode {
                ViewMode::Board | ViewMode::List => self.card_title_for(ix, &self.card_stand(ix, &agents), &agents, title, cx),
                _ => title,
            };
            out.push_str(&format!("  {} card {ix}: {title}{word}{marks}\n", if overview.cursor == ix { ">" } else { " " }));
            // A tab whose programs all ended says so under its card's line, and whether a press restarts it (no line for any other tab).
            if let Some(ended) = self.ended_of(&self.tabs[ix], cx) {
                out.push_str(&format!("      ended: {} (restart: {})\n", ended.words, if ended.restart { "yes" } else { "no" }));
            }
            // What a card of the Board says under its title, in the words it uses, for a script to read.
            if overview.mode.inbox() {
                let column = self.tab_column(ix, &agents, cx);
                let glance = self.board_glance(ix, column, &self.card_stand(ix, &agents), &agents, overview, cx);
                out.push_str(&format!("      board: {}\n", glance.describe(column)));
                // The line of the task that the row of the List and the lane of the Timeline say (`-` when the card has only its filler).
                out.push_str(&format!("      told: {}\n", glance.told.as_deref().unwrap_or("-")));
                // What the Board's card says under its facts: `-` for a card that is done and has no words of its own (a shell in a tab).
                out.push_str(&format!("      said: {}\n", if glance.said.is_empty() { "-" } else { glance.said.as_str() }));
                if let Some(laid) = &laid {
                    out.push_str(&format!("      kin: {}, own tray {}\n", self.kin_words(ix, laid, &agents), laid.own[ix].label()));
                    // How a card of a family says it stands itself at the end of its title (`-` for a card in the tray of its own state).
                    out.push_str(&format!("      word: {}\n", self.word_words(ix, laid, &agents)));
                    // Whose a row of the List is, said beside its name, where its head is another tab (`under <name>`).
                    if overview.mode == ViewMode::List
                        && let Some(head) = laid.under[ix]
                    {
                        out.push_str(&format!("      under: {}\n", titles.as_ref().map_or_else(|| self.tab_label(head, cx).0, |titles| titles[head].clone())));
                    }
                    out.push_str(&format!("      foot: {}\n", self.foot_words(ix, laid, &agents, cx)));
                    // What the foot is set in: the colour of what asks for the person, or the quiet one (`FootInk`).
                    out.push_str(&format!("      ink: {}\n", self.foot_ink_words(ix, &agents, overview.mode == ViewMode::Board)));
                    // Which file two Worktrees share, for a card that says `Same file as NAME` (no line for any other).
                    if let Some(same) = self.session.same_file(self.tabs[ix].focused) {
                        out.push_str(&format!("      detail: {}\n", steps::same_file_detail(&same.path)));
                    }
                    // The helpers of the Manager that are over, when this card is the last of its family and carries their block.
                    if overview.mode == ViewMode::Board
                        && let Some(block) = self.closed_block(ix, laid)
                    {
                        for line in block.describe() {
                            out.push_str(&format!("      {line}\n"));
                        }
                    }
                }
            }
        }
        out.push_str(&format!("  {} card +\n", if overview.cursor >= self.tabs.len() { ">" } else { " " }));
        if overview.mode == ViewMode::Timeline {
            self.timeline_describe(overview, &agents, out, cx);
        }
    }
}

/// Paints the miniature of a tab inside its hover card.
pub(super) fn hover_thumbnail(arts: Vec<Art>, theme: Theme) -> impl IntoElement {
    thumbnail(arts, theme, Rc::new(Cell::new(Duration::ZERO)))
}

/// The miniature of a tab, painted straight to the screen: the bars of text, the blocks, the cursor, over the pane's own
/// colour. Nothing is shaped, so a card is a few hundred rectangles.
fn thumbnail(arts: Vec<Art>, theme: Theme, painted: Rc<Cell<Duration>>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let began = widgets::now();
            let width = crate::scale::design(f32::from(bounds.size.width));
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for art in &arts {
                    let corners = corners_of(&art.rect, width);
                    let area = Bounds::new(
                        point(bounds.origin.x + px(art.rect.x), bounds.origin.y + px(art.rect.y)),
                        size(px(art.rect.w), px(art.rect.h)),
                    );
                    match &art.show {
                        Show::Screen(picture) => paint_screen(window, area, picture, corners),
                        Show::Chat(blocks) => paint_chat(window, area, blocks, theme, corners),
                    }
                    // What ended is not a screen that goes on: the picture of it is put out, as a lit one is that nothing is writing to.
                    if art.ended {
                        window.paint_quad(quad(area, corners, to_hsla(theme.term.bg).opacity(ENDED_VEIL), 0.0, gpui_kit::transparent_black(), BorderStyle::Solid));
                    }
                }
            });
            painted.set(painted.get() + widgets::now().saturating_duration_since(began));
        },
    )
    .absolute()
    .size_full()
}

/// How much of the pane's own colour is laid over the picture of a pane whose program ended (`Art::ended`): the text is still there to be seen
/// (what it printed last may be what the person came to find) but is plainly not alive.
const ENDED_VEIL: f32 = 0.6;

/// How much of its colour the bars of text are painted in: enough to read as text from a distance, not as lines.
const TEXT_ALPHA: f32 = 0.72;

/// A bar, with its ends round.
fn bar(window: &mut Window, at: Bounds<Pixels>, colour: Hsla) {
    let round = f32::from(at.size.height.min(at.size.width)) / 2.0;
    window.paint_quad(quad(at, px(round), colour, 0.0, gpui_kit::transparent_black(), BorderStyle::Solid));
}

/// The corners of a pane's quad in the picture, which is `width` wide: a small round, but where the pane is at a top
/// corner of the card they are the card's own, so that the pane does not stand out of them.
fn corners_of(rect: &Rect, width: f32) -> Corners<Pixels> {
    let (small, big) = (px(design::R_SMALL), px(CARD_CORNER));
    let top = rect.y < 0.5;
    Corners {
        top_left: if top && rect.x < 0.5 { big } else { small },
        top_right: if top && width - (rect.x + rect.w) < 0.5 { big } else { small },
        bottom_right: small,
        bottom_left: small,
    }
}

fn paint_screen(window: &mut Window, area: Bounds<Pixels>, picture: &thumb::Picture, corners: Corners<Pixels>) {
    window.paint_quad(quad(area, corners, to_hsla(picture.bg), 0.0, gpui_kit::transparent_black(), BorderStyle::Solid));
    if picture.cols == 0 || picture.lines == 0 {
        return;
    }
    // The screen is drawn a little in from the edge of the pane, as a terminal does, so that the text does not touch the
    // card.
    let pad = (f32::from(area.size.width).min(f32::from(area.size.height)) * 0.025).clamp(1.5, 6.0);
    let (left, top) = (f32::from(area.origin.x) + pad, f32::from(area.origin.y) + pad);
    let (inner_w, inner_h) = ((f32::from(area.size.width) - 2.0 * pad).max(1.0), (f32::from(area.size.height) - 2.0 * pad).max(1.0));
    let (cell_w, cell_h) = (inner_w / picture.cols as f32, inner_h / picture.lines as f32);
    let place = |col: f32, row: f32, w: f32, h: f32, down: f32| {
        Bounds::new(point(px(left + col * cell_w), px(top + row * cell_h + down)), size(px(w), px(h)))
    };
    // The text is a bar a little over half as high as a row, in the middle of it.
    let height = (cell_h * 0.55).max(1.0);
    // The backgrounds first, so that the text is painted over them.
    for back in [true, false] {
        for (row, runs) in picture.rows.iter().enumerate() {
            for run in runs.iter().filter(|run| run.back == back) {
                let (col, width) = (f32::from(run.col), f32::from(run.len) * cell_w);
                if back {
                    window.paint_quad(fill(place(col, row as f32, width, cell_h, 0.0), to_hsla(run.colour).opacity(0.92)));
                } else {
                    // A hair off each bar, so that two next to one another are two.
                    let width = (width - (cell_w * 0.3).min(0.8)).max(1.0);
                    bar(window, place(col, row as f32, width, height, (cell_h - height) / 2.0), to_hsla(run.colour).opacity(TEXT_ALPHA));
                }
            }
        }
    }
    if let Some((row, col)) = picture.cursor {
        window.paint_quad(fill(place(col as f32, row as f32, cell_w.max(2.0), cell_h, 0.0), to_hsla(picture.cursor_colour).opacity(0.9)));
    }
}

fn paint_chat(window: &mut Window, area: Bounds<Pixels>, blocks: &[thumb::Block], theme: Theme, corners: Corners<Pixels>) {
    window.paint_quad(quad(area, corners, to_hsla(theme.term.bg), 0.0, gpui_kit::transparent_black(), BorderStyle::Solid));
    for block in blocks {
        let at = Bounds::new(point(area.origin.x + px(block.x), area.origin.y + px(block.y)), size(px(block.w), px(block.h)));
        match block.shape {
            // accent: own-colour — the miniature of a tab draws the person's lines in the accent
            thumb::Shape::User => bar(window, at, theme.accent.opacity(0.85)),
            thumb::Shape::Agent => bar(window, at, theme.text.opacity(0.5)),
            thumb::Shape::Tool => bar(window, at, theme.text_dim.opacity(0.6)),
            thumb::Shape::Ask => bar(window, at, theme.waiting.opacity(0.9)),
            thumb::Shape::Square => {
                // accent: own-colour — the miniature of a tab draws a square block in the accent
                window.paint_quad(quad(at, px(1.0), theme.accent.opacity(0.75), 0.0, gpui_kit::transparent_black(), BorderStyle::Solid))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_width_has_as_many_columns_as_fit_at_the_least_and_the_cards_fill_it_up_to_the_most() {
        // 1000 wide: four at 241 (a fifth would be 188).
        let (cols, card) = columns_for(1000.0);
        assert_eq!(cols, 4);
        assert!((card - 241.0).abs() < 0.5, "{card}");
        // The cards are never narrower than the least, nor wider than the most, wherever the width falls.
        for width in (220..3000).step_by(7) {
            let (cols, card) = columns_for(width as f32);
            assert!((CARD_MIN..=CARD_MAX).contains(&card), "{width}: {cols} of {card}");
            assert!(cols as f32 * card + (cols - 1) as f32 * CARD_GAP <= width as f32 + 0.01, "{width}: {cols} of {card}");
        }
        // Few columns would be wider than the most: they stop there.
        assert_eq!(columns_for(300.0), (1, CARD_MAX));
        // Just enough for two, and just short of it.
        assert_eq!(columns_for(2.0 * CARD_MIN + CARD_GAP).0, 2);
        assert_eq!(columns_for(2.0 * CARD_MIN + CARD_GAP - 1.0).0, 1);
        // A window narrower than a card gets one, as wide as the window.
        assert_eq!(columns_for(180.0), (1, 180.0));
    }

    #[test]
    fn left_and_right_go_card_by_card_and_wrap_round_the_whole_grid() {
        // Seven cards, three to a row: 0 1 2 / 3 4 5 / 6.
        assert_eq!(step(0, 7, 3, Way::Right), 1);
        assert_eq!(step(2, 7, 3, Way::Right), 3, "the end of a row goes on to the next");
        assert_eq!(step(6, 7, 3, Way::Right), 0, "the last wraps to the first");
        assert_eq!(step(0, 7, 3, Way::Left), 6, "the first wraps to the last");
        assert_eq!(step(4, 7, 3, Way::Left), 3);
    }

    #[test]
    fn up_and_down_go_by_rows_and_wrap_round_the_column() {
        assert_eq!(step(1, 7, 3, Way::Down), 4);
        assert_eq!(step(4, 7, 3, Way::Up), 1);
        // Down from the last row is the top of the column; up from the top is the bottom of it.
        assert_eq!(step(6, 7, 3, Way::Down), 0);
        assert_eq!(step(0, 7, 3, Way::Up), 6);
        // The last row is short: below the second column there is nothing, and its last card is what is gone to.
        assert_eq!(step(5, 7, 3, Way::Down), 6);
        assert_eq!(step(1, 7, 3, Way::Up), 6);
        assert_eq!(step(2, 7, 3, Way::Up), 6);
        // A full last row keeps the column.
        assert_eq!(step(4, 6, 3, Way::Down), 1);
        assert_eq!(step(1, 6, 3, Way::Up), 4);
    }

    #[test]
    fn the_arrows_are_safe_with_one_card_none_and_a_cursor_past_the_end() {
        for way in [Way::Left, Way::Right, Way::Up, Way::Down] {
            assert_eq!(step(0, 1, 4, way), 0);
            assert_eq!(step(0, 0, 4, way), 0);
            assert!(step(99, 5, 2, way) < 5);
            // One column is a list: left and right are as up and down but for the wrap.
            assert!(step(2, 5, 1, way) < 5);
        }
        assert_eq!(step(2, 5, 1, Way::Down), 3);
        assert_eq!(step(4, 5, 1, Way::Down), 0);
    }

    #[test]
    fn a_pane_has_the_cards_corner_only_where_it_meets_the_cards_top_corners() {
        let (small, big) = (px(design::R_SMALL), px(CARD_CORNER));
        // The one pane of a tab fills the picture: round at the top as the card is, a small round below, where the title row is.
        let whole = corners_of(&Rect::new(0.0, 0.0, 200.0, 125.0), 200.0);
        assert_eq!((whole.top_left, whole.top_right, whole.bottom_left, whole.bottom_right), (big, big, small, small));
        // Split in two side by side, a hairline between: each has one of the card's corners.
        let left = corners_of(&Rect::new(0.0, 0.0, 99.5, 125.0), 200.0);
        let right = corners_of(&Rect::new(100.5, 0.0, 99.5, 125.0), 200.0);
        assert_eq!((left.top_left, left.top_right), (big, small));
        assert_eq!((right.top_left, right.top_right), (small, big));
        // A pane that is under another is at no top corner at all.
        let below = corners_of(&Rect::new(0.0, 62.5, 200.0, 62.5), 200.0);
        assert_eq!((below.top_left, below.top_right), (small, small));
    }

    #[test]
    fn the_cards_come_up_one_after_the_other_and_are_whole_when_the_last_is_in() {
        let total = widgets::stagger_total(ENTER_STAGGERED, ENTER_STEP, widgets::FADE);
        // At the start none has come; at the end, and after it, all are whole: forty of them as well as eight.
        for ix in [0, 1, 7, 8, 39] {
            assert_eq!(card_way(true, Duration::ZERO, None, ix), 0.0, "card {ix}");
            assert_eq!(card_way(true, total, None, ix), 1.0, "card {ix}");
            assert_eq!(card_way(true, total * 3, None, ix), 1.0, "card {ix}");
        }
        // A card starts a step after the one before it: 30 ms in, the first has gone on and the third has just begun.
        let at = Duration::from_millis(30);
        assert!(card_way(true, at, None, 0) > card_way(true, at, None, 1));
        assert!(card_way(true, at, None, 1) > 0.0);
        assert_eq!(card_way(true, at, None, 2), 0.0);
        // It never goes back while it comes, and it is quicker to be whole than the whole is.
        for ix in 0..10 {
            let mut last = 0.0;
            for ms in (0..=total.as_millis() as u64).step_by(5) {
                let way = card_way(true, Duration::from_millis(ms), None, ix);
                assert!(way >= last, "card {ix} at {ms} ms");
                last = way;
            }
        }
        assert!(is_moving(true, total - Duration::from_millis(1), None));
        assert!(!is_moving(true, total, None));
    }

    #[test]
    fn the_overview_goes_all_at_once_in_a_hundred_and_twenty_milliseconds() {
        for ix in [0, 3, 20] {
            assert_eq!(card_way(true, Duration::from_secs(5), Some(Duration::ZERO), ix), 1.0);
            assert_eq!(card_way(true, Duration::from_secs(5), Some(EXIT), ix), 0.0);
            // All together: the cards of every place are at the same point of the way out.
            let half = card_way(true, Duration::from_secs(5), Some(EXIT / 2), ix);
            assert!((half - 0.5).abs() < 1e-5, "{ix}: {half}");
        }
        assert_eq!(veil_way(true, Duration::from_secs(5), Some(Duration::ZERO)), 1.0);
        assert_eq!(veil_way(true, Duration::from_secs(5), Some(EXIT)), 0.0);
        assert!(is_moving(true, Duration::from_secs(5), Some(EXIT - Duration::from_millis(1))));
        assert!(!is_moving(true, Duration::from_secs(5), Some(EXIT)));
        // The veil comes with the first card and is whole before the last is.
        assert_eq!(veil_way(true, Duration::ZERO, None), 0.0);
        assert_eq!(veil_way(true, widgets::FADE, None), 1.0);
        let mut last = 0.0;
        for ms in 0..=150 {
            let way = veil_way(true, Duration::from_millis(ms), None);
            assert!(way >= last);
            last = way;
        }
    }

    #[test]
    fn where_motion_is_not_wanted_the_overview_is_whole_at_once_and_asks_for_nothing() {
        for (entered, leaving) in [(Duration::ZERO, None), (Duration::from_millis(40), None), (Duration::ZERO, Some(Duration::from_millis(30)))] {
            assert_eq!(card_way(false, entered, leaving, 0), 1.0);
            assert_eq!(card_way(false, entered, leaving, 5), 1.0);
            assert_eq!(veil_way(false, entered, leaving), 1.0);
            assert!(!is_moving(false, entered, leaving));
        }
        // The size of a card that is whole is its own, so that the plain card is built, not a wrapper round it.
        assert_eq!(widgets::scaled(1.0, ENTER_FROM, card_way(false, Duration::ZERO, None, 0)), 1.0);
    }

    #[test]
    fn only_the_rows_in_view_are_drawn() {
        let row = 196.0;
        // At the top of a room that holds two rows and a bit: three rows touch it.
        assert_eq!(visible_rows(0.0, 500.0, row, 10), (0, 3));
        // Scrolled a row and a half down: the second row is half in view, and three more follow.
        assert_eq!(visible_rows(1.5 * row, 500.0, row, 10), (1, 5));
        // At the end there is no more than there is.
        assert_eq!(visible_rows(9.0 * row, 500.0, row, 10), (9, 10));
        // Forty tabs, four to a row: eleven rows, and a room of five of them draws five or six, not all.
        let (first, last) = visible_rows(0.0, 5.0 * row, row, 11);
        assert_eq!((first, last), (0, 5));
        assert_eq!(visible_rows(0.0, 500.0, row, 0), (0, 0));
        // Always at least the row it is at.
        assert_eq!(visible_rows(0.0, 0.0, row, 3), (0, 1));
    }

    #[test]
    fn a_tab_stands_as_the_pane_that_most_wants_a_look_does_in_the_one_order_of_agents() {
        use crate::activity::Stand;
        assert_eq!(stand_of(&[rail::Look::Working, rail::Look::Waiting, rail::Look::Error], false), Stand::NeedsYou);
        assert_eq!(stand_of(&[rail::Look::Working, rail::Look::Error], false), Stand::Failed);
        assert_eq!(stand_of(&[rail::Look::Working, rail::Look::Idle], true), Stand::Unread);
        assert_eq!(stand_of(&[rail::Look::Waiting], true), Stand::NeedsYou, "a ring does not outrank a question");
        assert_eq!(stand_of(&[rail::Look::Working, rail::Look::Done], false), Stand::Running);
        assert_eq!(stand_of(&[rail::Look::Idle, rail::Look::Done], false), Stand::Draft);
        assert_eq!(stand_of(&[rail::Look::Done], false), Stand::Done);
        assert_eq!(stand_of(&[], false), Stand::Draft);
    }

    #[test]
    fn classify_tab_places_tabs_in_needs_input_working_review_ready_and_idle_done_columns() {
        assert_eq!(classify_tab(&[rail::Look::Waiting], false, 0), Column::NeedsInput);
        assert_eq!(classify_tab(&[rail::Look::Error], false, 0), Column::NeedsInput);
        assert_eq!(classify_tab(&[rail::Look::Idle], true, 0), Column::NeedsInput);
        assert_eq!(
            classify_tab(&[rail::Look::Working, rail::Look::Waiting], false, 5),
            Column::NeedsInput,
            "Needs Input takes priority over Working and dirty files"
        );
        assert_eq!(classify_tab(&[rail::Look::Working], false, 0), Column::Working);
        assert_eq!(
            classify_tab(&[rail::Look::Working, rail::Look::Done], false, 3),
            Column::Working,
            "Working takes priority over dirty files"
        );
        assert_eq!(classify_tab(&[rail::Look::Done], false, 2), Column::ReviewReady);
        // A shell, or an agent that has done nothing yet, in a folder with changes is done, not for review (`review_tests`).
        assert_eq!(classify_tab(&[rail::Look::Idle], false, 1), Column::IdleDone);
        assert_eq!(classify_tab(&[], false, 4), Column::IdleDone);
        assert_eq!(classify_tab(&[rail::Look::Done], false, 0), Column::IdleDone);
        assert_eq!(classify_tab(&[rail::Look::Idle], false, 0), Column::IdleDone);
        assert_eq!(classify_tab(&[], false, 0), Column::IdleDone);
    }

    #[test]
    fn step_board_navigates_within_and_across_kanban_columns_and_never_selects_new_tab() {
        let by_col = [vec![2, 5], vec![1], Vec::new(), vec![0, 3, 4]];
        // Up and down wrap within the column.
        assert_eq!(step_board(&by_col, 2, Way::Down), 5);
        assert_eq!(step_board(&by_col, 5, Way::Down), 2);
        assert_eq!(step_board(&by_col, 0, Way::Up), 4);
        assert_eq!(step_board(&by_col, 4, Way::Down), 0);
        // Right jumps to the next non-empty column, clamping row index.
        assert_eq!(step_board(&by_col, 5, Way::Right), 1);
        assert_eq!(step_board(&by_col, 1, Way::Right), 0, "skips empty ReviewReady column");
        assert_eq!(step_board(&by_col, 4, Way::Right), 5, "wraps from IdleDone row 2 to NeedsInput clamped row 1");
        // Left jumps to the previous non-empty column.
        assert_eq!(step_board(&by_col, 0, Way::Left), 1, "skips empty ReviewReady column going left");
        assert_eq!(step_board(&by_col, 2, Way::Left), 0, "wraps left from NeedsInput row 0 to IdleDone row 0");
        // Out-of-bounds cursor (e.g. tabs.len() from Grid '+' card) snaps into the first non-empty column, onto its first card: any arrow
        // lands there, as the List's do (it was the second card of that column for Down: the step was taken from nowhere).
        assert_eq!(step_board(&by_col, 6, Way::Down), 2);
    }

    /// A tab as the window places it: `plain` is where it would lie with no ring, so a tab that is only unread (its agent ended while the
    /// person was away) is in the first tray by `column` and rests under Done by `plain`, as no window gives it `plain` of the first tray
    /// (a tab whose own state is that calls for the person by itself: `lay_out`'s `calls`, build144).
    fn placed(column: Column, stand: crate::activity::Stand, head: Option<usize>) -> Placed {
        let plain = if stand == crate::activity::Stand::Unread { Column::IdleDone } else { column };
        Placed { column, plain, stand, head, shell: false }
    }

    /// 0 works alone. 1 works and began 2 (works), 3 (asks) and 4 (done). 5 is done alone.
    fn a_family_of_four() -> Vec<Placed> {
        use crate::activity::Stand::*;
        vec![
            placed(Column::Working, Running, None),
            placed(Column::Working, Running, None),
            placed(Column::Working, Running, Some(1)),
            placed(Column::NeedsInput, NeedsYou, Some(1)),
            placed(Column::IdleDone, Done, Some(1)),
            placed(Column::IdleDone, Done, None),
        ]
    }

    #[test]
    fn the_cards_of_what_a_tab_began_stand_under_it_in_the_tray_of_the_one_of_them_that_most_wants_the_person() {
        let laid = lay_out(&a_family_of_four());
        // 3 asks, so the family is in the first tray, with its head first and what it began after it, what asks first.
        assert_eq!(laid.by_col, [vec![1, 3, 2, 4], vec![0], vec![], vec![5]]);
        assert_eq!(laid.under, [None, None, Some(1), Some(1), Some(1), None]);
        assert_eq!(laid.kids[1], [3, 2, 4]);
        assert!(laid.kids[0].is_empty() && laid.kids[5].is_empty(), "a tab that began nothing has nothing under it");
        // Each card still says how its own tab stands: 2 works under a head that is in the first tray.
        assert_eq!(laid.own, [Column::Working, Column::Working, Column::Working, Column::NeedsInput, Column::IdleDone, Column::IdleDone]);
    }

    #[test]
    fn a_family_that_asks_for_nothing_stays_where_its_head_is_in_the_order_of_the_tabs() {
        use crate::activity::Stand::*;
        let laid = lay_out(&[
            placed(Column::Working, Running, None),
            placed(Column::Working, Running, None),
            placed(Column::Working, Running, Some(1)),
            placed(Column::NeedsInput, Failed, None),
            placed(Column::NeedsInput, NeedsYou, None),
        ]);
        // What asks, then what failed, in the first tray; the tabs of the second in their own order, a family as one.
        assert_eq!(laid.by_col, [vec![4, 3], vec![0, 1, 2], vec![], vec![]]);
        // A head that runs with a card that is done under it stays in its tray, and does not go to the one of what is done.
        let laid = lay_out(&[placed(Column::Working, Running, None), placed(Column::IdleDone, Done, Some(0))]);
        assert_eq!(laid.by_col, [vec![], vec![0, 1], vec![], vec![]]);
        // A family of what is done is in the last tray, a head that is done with a card that is in review under it, in review.
        let laid = lay_out(&[placed(Column::IdleDone, Done, None), placed(Column::ReviewReady, Unread, Some(0))]);
        assert_eq!(laid.by_col, [vec![], vec![], vec![0, 1], vec![]]);
    }

    #[test]
    fn what_a_tab_under_a_head_began_stands_under_the_head_too_and_not_under_a_card_that_is_a_kid() {
        use crate::activity::Stand::*;
        let laid = lay_out(&[
            placed(Column::Working, Running, None),
            placed(Column::Working, Running, Some(0)),
            placed(Column::Working, Running, Some(1)),
        ]);
        assert_eq!(laid.under, [None, Some(0), Some(0)]);
        assert_eq!(laid.kids, [vec![1, 2], vec![], vec![]]);
        assert_eq!(laid.by_col[1], [0, 1, 2]);
        // The kids are in the order of how each stands, and in the order of the tabs where they stand alike.
        let laid = lay_out(&[
            placed(Column::Working, Running, None),
            placed(Column::Working, Draft, Some(0)),
            placed(Column::Working, Running, Some(0)),
            placed(Column::Working, Running, Some(0)),
        ]);
        assert_eq!(laid.kids[0], [2, 3, 1]);
    }

    #[test]
    fn heads_that_go_round_or_that_are_not_there_leave_a_tab_alone() {
        use crate::activity::Stand::Running;
        let laid = lay_out(&[
            placed(Column::Working, Running, Some(1)),
            placed(Column::Working, Running, Some(0)),
            placed(Column::Working, Running, Some(9)),
            placed(Column::Working, Running, Some(3)),
            // Under a cycle: it cannot be told whom it stands under.
            placed(Column::Working, Running, Some(0)),
        ]);
        assert!(laid.under.iter().all(Option::is_none), "{:?}", laid.under);
        assert_eq!(laid.by_col[1], [0, 1, 2, 3, 4], "each card is drawn once, in the order of the tabs");
        assert_eq!(lay_out(&[]), Laid::default(), "no tabs, no cards");
    }

    #[test]
    fn the_heads_of_the_tabs_are_found_from_the_panes_that_began_them_and_never_from_a_pane_of_their_own_tab() {
        // Tab 0 holds panes 1 and 2, tab 1 pane 3, tab 2 panes 4 and 5.
        let tabs = vec![vec![1, 2], vec![3], vec![4, 5]];
        let began = |pane: PaneId| match pane {
            3 => Some(2),     // pane 3 was begun by pane 2, which is in tab 0
            5 => Some(4),     // pane 5 was begun by pane 4, which is in its own tab
            4 => Some(77),    // pane 4 was begun by a pane that is in no tab
            _ => None,
        };
        assert_eq!(heads_of(&tabs, began), [None, Some(0), None]);
        assert_eq!(heads_of(&[], began), Vec::<Option<usize>>::new());
    }

    #[test]
    fn the_arrows_go_down_a_family_from_its_head_and_through_its_trays_and_every_card_is_in_a_tray_once() {
        let laid = lay_out(&a_family_of_four());
        let by_col = &laid.by_col;
        assert_eq!(step_board(by_col, 1, Way::Down), 3, "the head goes to the first card under it");
        assert_eq!(step_board(by_col, 3, Way::Down), 2);
        assert_eq!(step_board(by_col, 4, Way::Down), 1, "and the last card of the family goes round to the head");
        assert_eq!(step_board(by_col, 1, Way::Up), 4);
        assert_eq!(step_board(by_col, 2, Way::Right), 0, "right goes to the next tray at the row it is on, or the last one there");
        assert_eq!(step_board(by_col, 0, Way::Left), 1, "left from the second tray goes back to the family's tray");
        // The List goes through the same rows, one at a time.
        let (mut rows, mut at) = (Vec::new(), 1);
        for _ in 0..6 {
            rows.push(at);
            at = step_list(by_col, at, Way::Down);
        }
        assert_eq!(rows, [1, 3, 2, 4, 0, 5]);
        assert_eq!(step_list(by_col, 5, Way::Down), 1, "past the last row it is the first");
        // However the heads are, every tab is in one tray, once, and what stands under a head follows its head or a card beside it.
        let mut seed = 0x9e37_79b9_u32;
        let mut next = move |below: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) % below
        };
        for round in 0..300 {
            let count = 1 + next(8) as usize;
            let tabs: Vec<Placed> = (0..count)
                .map(|_| {
                    let head = (next(3) != 0).then(|| next(count as u32 + 1) as usize);
                    let stand = [crate::activity::Stand::NeedsYou, crate::activity::Stand::Running, crate::activity::Stand::Done][next(3) as usize];
                    placed(Column::ALL[next(4) as usize], stand, head)
                })
                .collect();
            let laid = lay_out(&tabs);
            let mut all: Vec<usize> = laid.by_col.iter().flatten().copied().collect();
            all.sort();
            assert_eq!(all, (0..count).collect::<Vec<_>>(), "round {round}: {tabs:?} -> {:?}", laid.by_col);
            for (ix, under) in laid.under.iter().enumerate() {
                let Some(head) = *under else { continue };
                assert!(laid.under[head].is_none(), "round {round}: a head is not under another");
                let (slot, row) = laid.by_col.iter().enumerate().find_map(|(slot, tray)| tray.iter().position(|&one| one == ix).map(|row| (slot, row))).unwrap();
                let tray = &laid.by_col[slot];
                let head_row = tray.iter().position(|&one| one == head).expect("a card is in the tray of its head");
                assert!(head_row < row && tray[head_row..=row].iter().all(|&one| one == head || laid.under[one] == Some(head)), "round {round}: {tray:?}");
            }
        }
    }

    /// What is on the screen after `door` was pressed with `open` on it and `last` the form used last, as the window does it: opened or
    /// switched to the door's view, or put away.
    fn after(open: Option<ViewMode>, door: Door, last: ViewMode) -> Option<ViewMode> {
        match door.pressed(open, last) {
            Pressed::Open(view) | Pressed::Switch(view) => Some(view),
            Pressed::Close => None,
        }
    }

    #[test]
    fn the_bars_one_door_opens_the_form_that_was_used_last_and_show_all_tabs_opens_the_grid() {
        for last in [ViewMode::Board, ViewMode::List, ViewMode::Grid, ViewMode::Timeline] {
            assert_eq!(Door::Board.pressed(None, last), Pressed::Open(last));
            assert_eq!(Door::AllTabs.pressed(None, last), Pressed::Open(ViewMode::Grid));
            assert_eq!((Door::AllTabs.view(last), Door::Board.view(last)), (ViewMode::Grid, last));
        }
    }

    #[test]
    fn the_bars_door_puts_the_overview_away_from_any_of_its_forms() {
        for open in [ViewMode::Board, ViewMode::List, ViewMode::Grid, ViewMode::Timeline] {
            assert_eq!(Door::Board.pressed(Some(open), ViewMode::Board), Pressed::Close, "{open:?}");
        }
    }

    #[test]
    fn show_all_tabs_puts_the_grid_away_and_goes_over_to_it_from_the_other_forms() {
        assert_eq!(Door::AllTabs.pressed(Some(ViewMode::Grid), ViewMode::Grid), Pressed::Close);
        for open in [ViewMode::Board, ViewMode::List, ViewMode::Timeline] {
            assert_eq!(Door::AllTabs.pressed(Some(open), open), Pressed::Switch(ViewMode::Grid), "{open:?}");
        }
    }

    #[test]
    fn the_bars_door_after_the_list_was_used_is_the_list_and_after_the_grid_is_the_grid() {
        // The owner's words (2026-10-20): one door, and it opens where the person was last.
        assert_eq!(after(None, Door::Board, ViewMode::Board), Some(ViewMode::Board), "the first time it is the Board");
        assert_eq!(after(None, Door::Board, ViewMode::List), Some(ViewMode::List));
        assert_eq!(after(None, Door::Board, ViewMode::Grid), Some(ViewMode::Grid));
        assert_eq!(after(Some(ViewMode::List), Door::Board, ViewMode::List), None, "and the same button puts it away");
    }

    #[test]
    fn the_bars_door_is_lit_while_any_form_is_open_and_show_all_tabs_only_for_the_grid() {
        for (open, all_tabs, board) in [
            (None, false, false),
            (Some(ViewMode::Grid), true, true),
            (Some(ViewMode::Board), false, true),
            (Some(ViewMode::List), false, true),
            (Some(ViewMode::Timeline), false, true),
        ] {
            assert_eq!((Door::AllTabs.lit(open), Door::Board.lit(open)), (all_tabs, board), "{open:?}");
            for door in [Door::AllTabs, Door::Board] {
                assert_eq!(door.lit(open), door.pressed(open, ViewMode::Board) == Pressed::Close, "{door:?} with {open:?}");
            }
        }
    }

    #[test]
    fn the_keyboard_in_the_form_of_a_task_over_the_overview_is_not_the_person_moving_on() {
        // The old rule was `palette || !front_is_active || !focused`: the form's own place for the keyboard (a prompt, not the overview) was
        // the person having left, and the Board went the moment New Task was pressed.
        let old = |palette: bool, front: bool, focused: bool| palette || !front || !focused;
        // Of the sixteen ways the four can be, these are the ones where the person is still in the overview: the keyboard is in it, or in
        // the form that is over it, and no palette is up and no other tab is in front.
        let stays = [(false, true, true, false), (false, true, true, true), (false, true, false, true)];
        for palette in [false, true] {
            for front in [false, true] {
                for focused in [false, true] {
                    for form in [false, true] {
                        let left = overview_left(palette, front, focused, form);
                        assert_eq!(left, !stays.contains(&(palette, front, focused, form)), "palette {palette}, front is active {front}, keyboard {focused}, form {form}");
                        // The form is the only thing that changed: with none up, the rule is the old one.
                        if !form {
                            assert_eq!(left, old(palette, front, focused), "no form: palette {palette}, front is active {front}, keyboard {focused}");
                        }
                    }
                }
            }
        }
        // The one that was the bug: the Board, no palette, the same tab in front, the keyboard in the form.
        assert!(old(false, true, false) && !overview_left(false, true, false, true));
        // A palette or another tab in front is still the person going on, form or no form.
        assert!(overview_left(true, true, false, true) && overview_left(false, false, false, true));
    }

    #[test]
    fn the_columns_say_what_they_are_in_plain_words() {
        let words: Vec<&str> = Column::ALL.into_iter().map(Column::label).collect();
        // MENDED to the new fact (build157, item 8): the Board's lane for an agent that works is `Working`.
        assert_eq!(words, ["Needs you", "Working", "Review", "Done"]);
    }

    #[test]
    fn the_arrows_of_the_list_go_row_by_row_through_the_four_headings_and_round() {
        let by_col: [Vec<usize>; 4] = [vec![3], vec![], vec![0, 2], vec![1]];
        // The order of the rows: 3, 0, 2, 1.
        assert_eq!(step_list(&by_col, 3, Way::Down), 0);
        assert_eq!(step_list(&by_col, 0, Way::Down), 2);
        assert_eq!(step_list(&by_col, 1, Way::Down), 3, "past the last row it is the first");
        assert_eq!(step_list(&by_col, 3, Way::Up), 1, "before the first row it is the last");
        assert_eq!(step_list(&by_col, 2, Way::Left), 0);
        assert_eq!(step_list(&by_col, 2, Way::Right), 1);
        assert_eq!(step_list(&by_col, 9, Way::Down), 3, "a card that is not in the list sends the keys to its first row");
        assert_eq!(step_list(&Default::default(), 0, Way::Down), 0, "an empty list has nowhere to go");
    }

    #[test]
    fn the_views_say_what_they_are_to_a_script_and_the_board_the_list_and_the_timeline_are_the_inbox() {
        assert_eq!(
            [ViewMode::Grid, ViewMode::Board, ViewMode::List, ViewMode::Timeline].map(ViewMode::word),
            ["grid", "board", "list", "timeline"]
        );
        assert!(ViewMode::Board.inbox() && ViewMode::List.inbox() && ViewMode::Timeline.inbox() && !ViewMode::Grid.inbox());
    }

    #[test]
    fn the_arrows_of_the_timeline_go_pill_by_pill_along_a_lane_and_lane_by_lane_to_the_nearest_pill() {
        // Lane 0 has three pills, lane 1 none, lane 2 two, lane 3 one: where the middle of each is along the track.
        let lanes: Vec<Vec<f32>> = vec![vec![40.0, 200.0, 420.0], vec![], vec![100.0, 400.0], vec![300.0]];
        assert_eq!(step_timeline(&lanes, Some((0, 0)), Way::Right), (0, 1));
        assert_eq!(step_timeline(&lanes, Some((0, 2)), Way::Right), (0, 0), "past the last pill of a lane it is the first of that lane");
        assert_eq!(step_timeline(&lanes, Some((0, 0)), Way::Left), (0, 2), "before the first it is the last of that lane");
        // Down skips the lane with no pill, and takes the pill of the next that is nearest to where the keys were.
        assert_eq!(step_timeline(&lanes, Some((0, 1)), Way::Down), (2, 0), "200 is nearer to 100 than to 400");
        assert_eq!(step_timeline(&lanes, Some((0, 2)), Way::Down), (2, 1), "420 is nearer to 400");
        assert_eq!(step_timeline(&lanes, Some((2, 1)), Way::Down), (3, 0));
        assert_eq!(step_timeline(&lanes, Some((3, 0)), Way::Down), (0, 1), "round the whole of it: 300 is nearer to 200 than to 420");
        assert_eq!(step_timeline(&lanes, Some((0, 2)), Way::Up), (3, 0), "up from the first lane is the last one");
        assert_eq!(step_timeline(&lanes, Some((2, 0)), Way::Up), (0, 0), "lane 1 has nothing to stop at");
        // Of two pills as near, the later.
        assert_eq!(step_timeline(&[vec![100.0], vec![50.0, 150.0]], Some((0, 0)), Way::Down), (1, 1));
        // Keys that are nowhere yet, or on a pill that is not there any more, land on the latest pill of the first lane that has one.
        assert_eq!(step_timeline(&lanes, None, Way::Down), (0, 2));
        assert_eq!(step_timeline(&lanes, Some((1, 0)), Way::Right), (0, 2), "lane 1 has no pill");
        assert_eq!(step_timeline(&lanes, Some((3, 4)), Way::Left), (0, 2), "lane 3 has one pill, not five");
        assert_eq!(step_timeline(&lanes, Some((9, 0)), Way::Up), (0, 2), "there is no lane 9");
        assert_eq!(step_timeline(&[vec![], vec![50.0]], None, Way::Left), (1, 0), "the first lane that has a pill, and not the first lane");
        // Nothing to step to.
        assert_eq!(step_timeline(&[], None, Way::Down), (0, 0));
        assert_eq!(step_timeline(&[vec![], vec![]], Some((0, 0)), Way::Right), (0, 0));
        // One pill: every arrow stays on it.
        for way in [Way::Left, Way::Right, Way::Up, Way::Down] {
            assert_eq!(step_timeline(&[vec![10.0]], Some((0, 0)), way), (0, 0), "{way:?}");
        }
    }

    #[test]
    fn the_bar_counts_the_tabs_that_ask_and_the_ones_with_work_to_look_over() {
        use crate::activity::Stand::*;
        use Column::*;
        let of = |tabs: &[(Column, crate::activity::Stand)]| {
            let placed: Vec<Placed> = tabs.iter().map(|&(column, stand)| placed(column, stand, None)).collect();
            Alerts::of(&lay_out(&placed))
        };
        let none = of(&[(Working, Running), (IdleDone, Done), (IdleDone, Done)]);
        assert_eq!(none, Alerts::default());
        assert_eq!((none.total(), none.badge(), none.urgent()), (0, None, false));
        assert_eq!(none.words(), "Nothing waits for you");

        let review = of(&[(ReviewReady, Done), (Working, Running), (ReviewReady, Done)]);
        assert_eq!(review, Alerts { asking: 0, review: 2 });
        assert_eq!((review.badge().as_deref(), review.urgent()), (Some("2"), false));
        assert_eq!(review.words(), "2 to review");

        let asks = of(&[(NeedsInput, NeedsYou), (IdleDone, Done)]);
        assert_eq!((asks.badge().as_deref(), asks.urgent()), (Some("1"), true));
        assert_eq!(asks.words(), "1 tab needs you");

        let both = of(&[(NeedsInput, NeedsYou), (ReviewReady, Done), (NeedsInput, Failed), (Working, Running)]);
        assert_eq!(both, Alerts { asking: 2, review: 1 });
        assert_eq!(both.badge().as_deref(), Some("3"));
        assert_eq!(both.words(), "2 tabs need you, 1 to review");
    }

    /// How many cards call for the person, what the bar says of them, and what the head of the first tray says, from tabs that are
    /// `(own tray, how it stands, head)`.
    fn counted(tabs: &[(Column, crate::activity::Stand, Option<usize>)]) -> (usize, Alerts, String) {
        let placed: Vec<Placed> = tabs.iter().map(|&(column, stand, head)| placed(column, stand, head)).collect();
        let laid = lay_out(&placed);
        (laid.needs(), Alerts::of(&laid), head_words(Column::NeedsInput, laid.head(0)))
    }

    #[test]
    fn the_board_counts_what_asks_or_failed_where_there_is_no_family() {
        use crate::activity::Stand::*;
        use Column::*;
        // One asks, one failed, one ended unseen, one runs, one is done: three of them want the person, as the first tray has them.
        let (needs, alerts, head) = counted(&[
            (NeedsInput, NeedsYou, None),
            (NeedsInput, Failed, None),
            (NeedsInput, Unread, None),
            (Working, Running, None),
            (IdleDone, Done, None),
        ]);
        assert_eq!(needs, 3);
        assert_eq!(alerts, Alerts { asking: 3, review: 0 });
        assert_eq!(head, "Needs you 3", "a tray with no family says what it always said");
        // No tabs, nothing to say.
        assert_eq!(counted(&[]).0, 0);
    }

    #[test]
    fn a_manager_whose_family_asks_is_counted_for_what_asks_and_not_for_every_card_that_travels_with_it() {
        use crate::activity::Stand::*;
        use Column::*;
        // The picture of the manager: 0 is the manager (it was left unseen), 1 finished unseen, 2 asks, 3 failed.
        let (needs, alerts, head) = counted(&[
            (NeedsInput, Unread, None),
            (NeedsInput, Unread, Some(0)),
            (NeedsInput, NeedsYou, Some(0)),
            (NeedsInput, Failed, Some(0)),
        ]);
        assert_eq!(needs, 2);
        assert_eq!((alerts.words().as_str(), alerts.badge().as_deref()), ("2 tabs need you", Some("2")));
        assert_eq!(head, "Needs you 2", "the four cards of the family lie in the tray, and the head counts the two that call for the person");
        // The same when the manager still works and the pane that finished was seen: the family is in the first tray all the same.
        let (needs, alerts, head) = counted(&[
            (Working, Running, None),
            (IdleDone, Done, Some(0)),
            (NeedsInput, NeedsYou, Some(0)),
            (NeedsInput, Failed, Some(0)),
        ]);
        assert_eq!(needs, 2);
        assert_eq!(alerts.asking, 2);
        assert_eq!(head, "Needs you 2");
        // A manager that asks itself counts, and what travels with it does not.
        let (needs, _, head) = counted(&[(NeedsInput, NeedsYou, None), (IdleDone, Done, Some(0)), (IdleDone, Done, Some(0))]);
        assert_eq!(needs, 1);
        assert_eq!(head, "Needs you 1");
    }

    #[test]
    fn two_families_count_what_asks_in_each_and_the_cards_that_travel_with_them_together() {
        use crate::activity::Stand::*;
        use Column::*;
        // A: 0 works, 1 under it asks. B: 2 ended unseen, 3 under it failed, 4 under it is done. 5 is a tab by itself that asks.
        let (needs, alerts, head) = counted(&[
            (Working, Running, None),
            (NeedsInput, NeedsYou, Some(0)),
            (NeedsInput, Unread, None),
            (NeedsInput, Failed, Some(2)),
            (IdleDone, Done, Some(2)),
            (NeedsInput, NeedsYou, None),
        ]);
        assert_eq!(needs, 3);
        assert_eq!(alerts, Alerts { asking: 3, review: 0 });
        assert_eq!(head, "Needs you 3");
    }

    #[test]
    fn a_family_where_nothing_asks_counts_as_its_cards_do_and_a_family_that_rests_is_not_in_the_first_tray() {
        use crate::activity::Stand::*;
        use Column::*;
        // Every card of this family ended unseen and none speaks for the others: each wants the person, as before.
        let (needs, _, head) = counted(&[(NeedsInput, Unread, None), (NeedsInput, Unread, Some(0)), (IdleDone, Done, Some(0))]);
        assert_eq!(needs, 2);
        assert_eq!(head, "Needs you 2");
        // A family that works with a card under it that is done is in the second tray, and the first has nothing to say of it.
        let (needs, alerts, head) = counted(&[(Working, Running, None), (IdleDone, Done, Some(0))]);
        assert_eq!(needs, 0);
        assert_eq!(alerts, Alerts::default());
        assert_eq!(head, "Needs you 0");
        // A tray that is not the first says its cards as they are, a family in it or not.
        let laid = lay_out(&[placed(Working, Running, None), placed(IdleDone, Done, Some(0)), placed(Working, Running, None)]);
        assert_eq!(laid.head(1), 3);
        assert_eq!(laid.head(3), 0);
    }

    #[test]
    fn the_head_of_a_tray_says_its_word_and_its_number_and_nothing_of_whose_cards_they_are() {
        assert_eq!(head_words(Column::NeedsInput, 2), "Needs you 2");
        assert_eq!(head_words(Column::Working, 3), "Working 3");
        assert_eq!(head_words(Column::ReviewReady, 0), "Review 0");
        assert_eq!(head_words(Column::IdleDone, 14), "Done 14");
    }

    #[test]
    fn the_badge_of_the_bar_does_not_grow_past_two_digits() {
        let many = Alerts { asking: 70, review: 40 };
        assert_eq!(many.badge().as_deref(), Some("99+"));
    }
}

#[cfg(test)]
#[path = "overview/perf_tests.rs"]
mod perf_tests;

#[cfg(test)]
#[path = "overview/sentences_tests.rs"]
mod sentences_tests;

#[cfg(test)]
#[path = "overview/grid_ground_tests.rs"]
mod grid_ground_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "overview/hits_tests.rs"]
mod hits_tests;

/// What puts a tab in Review, and so into the number on the Board's button.
#[cfg(test)]
#[path = "overview/review_tests.rs"]
mod review_tests;

/// The Board follows the pull request: when it is read, and where a card lies and what the bar counts as the answers come (`build144_board_follows_pr`, t3 and t5).
#[cfg(all(test, feature = "offscreen"))]
#[path = "overview/placing_window_tests.rs"]
mod placing_window_tests;

