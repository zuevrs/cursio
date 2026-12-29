//! The Board: every tab that has an agent as a card, in the lane of what it needs from the person, so that with six agents going the one
//! that needs you is found by its place and not by reading names. It is the one form of the overview (the List, the Timeline and the Grid
//! of live miniatures were taken out): a panel over the panes, under the bar. Closed, nothing of it runs.
//!
//! The miniature of a pane (`Art`, `thumbnail`) is still drawn here for the hover card of a tab in the strip.

use super::*;
use crate::design::{self, Surface as _, Tone};
use crate::theme::to_hsla;
use crate::thumb;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::{BorderStyle, Bounds, ContentMask, Corners, Div, Pixels, fill, quad, size};

/// The cards of the Board: their facts, their buttons, and what is read for them.
mod board;
/// What a button of a card does: the card of a tab on the strip, which asks for the person, has the two of the Board's. `OfferPressed` is
/// an offer of an ask that was pressed (the Board's `Pressed`), which the bar over a Manager's field presses the same way
/// (`Workspace::family_choose`).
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
/// The Board drawn: trays, cards, and the header over them.
mod trays;
/// `Fix CI`, `Merge` and `Bring back` by name: the palette's word for each of the three buttons of a card that had none, pressing the very button.
mod acts_by_name;
pub(super) use acts_by_name::Doors;
/// A form that comes up over the overview and goes, in a window of GPUI's test platform.
#[cfg(all(test, feature = "offscreen"))]
mod form_over;
/// The key of Show the Board, the bar's button, and when the glyph is lit: one form, so both open and put away the same overview, and its
/// head has no choice of form.
#[cfg(all(test, feature = "offscreen"))]
mod bar_door_tests;
/// The overview is one form: the key opens the Board and puts it away, and its head has no choice of form.
#[cfg(all(test, feature = "offscreen"))]
mod one_form_tests;
/// The Answer and the Open of the Board, and where the keyboard is in the thread they bring up.
#[cfg(all(test, feature = "offscreen"))]
mod answer_tests;
/// The card of a tab whose folder has no git: no "clean", no Review and no Ship.
#[cfg(all(test, feature = "offscreen"))]
mod board_folder_tests;
/// Tab in the overview: its own stop and no leaving it.
#[cfg(all(test, feature = "offscreen"))]
mod keys_tests;
/// The Board's solid ground, its own close, and the panels that put it away.
#[cfg(all(test, feature = "offscreen"))]
mod close_tests;
/// The card that closing a tab asks while its agent works or waits, raised from a card of the Board: the Board stays under it.
#[cfg(all(test, feature = "offscreen"))]
mod close_ask_tests;
/// H, J, K and L in the overview go where the arrows go.
#[cfg(all(test, feature = "offscreen"))]
mod hjkl_tests;
/// The roster of a Terminal Manager's helpers in the head of its pane, with `Beside`, `To tab` and `Close done` (b1692).
#[cfg(all(test, feature = "offscreen"))]
mod roster_card_tests;
#[cfg(all(test, feature = "offscreen"))]
mod strip_helpers_tests;
/// A conversation that stands still in the Thread of a helper that is folded behind the chip of its Manager's group is said on the chip.
#[cfg(all(test, feature = "offscreen"))]
mod strip_helpers_call_tests;
/// Where a card lies once the pull request of its branch is one of the facts: the one function that says it (`classify_tab` is its first step).
mod placing;
/// The filter of the first lane to what one Automation made: the choice as data, and the chips in the header row.
mod from_automation;
#[cfg(test)]
mod from_automation_tests;
/// What the Board shows of its cards: the person's view of projects, agents, Computers and lanes with a family kept whole (`view_filter`), the views that are kept under a name
/// (`view_sets`), and the list in the header that chooses them (`view_menu`).
mod view_filter;
mod view_menu;
mod view_sets;
/// The keys that step to the next question and the one before it among the cards that the Board shows (`next_question`).
mod next_question;

/// What the Board stands on: the window's ground at full strength. The ground of a glass window lets the desktop through, and the Board lies over the
/// panes, so with that alpha the Thread under it read through the trays: the Board is always solid.
fn board_ground(theme: &Theme) -> Hsla {
    Hsla { a: 1.0, ..design::fill(theme, Tone::Ground) }
}

/// The room between the panel's edge and the cards.
const PANEL_PAD: f32 = 24.0;

/// Whether the overview is over by itself, asked before each frame: the palette is up (it has the keyboard), another tab is in front than the
/// one it was opened over (a click on the strip), or the keyboard is somewhere that is not the overview, which means the person has moved on.
/// The form of a task that came up over it, the card that closing a tab asks and the line that a view of the Board is named in (`form_open`) are the one place the keyboard may be besides the
/// overview: it is where the person went on purpose, over the overview and not away from it, and each gives the keyboard back when it goes (`keyboard_after_form`, `answer_close_ask`, `view_name_finish`).
pub(super) fn overview_left(palette_open: bool, front_is_active: bool, focused: bool, form_open: bool) -> bool {
    palette_open || !front_is_active || !(focused || form_open)
}

/// Which way an arrow goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Left,
    Right,
    Up,
    Down,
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
        // Keys that are on no card (the Board was opened over a plain shell, which has none) land on the first card and do not step from it.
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

/// How a tab stands on the Board for the place of its card: the tray it is in on its own, how it stands in the one order of agents, and
/// the tab that holds a pane which began a pane of this tab (the head of its family), when that is another tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Placed {
    pub(super) column: Column,
    /// The tray the tab would be in if nothing had rung or ended while the person was away: what its panes do and nothing more. A tab that
    /// is only unread is in the first tray (`column`) and this says which state it is in really, which is what tells a card that calls for
    /// the person from one that only travels with its family (`Laid::calls`).
    pub(super) plain: Column,
    pub(super) stand: crate::activity::Stand,
    pub(super) head: Option<usize>,
    /// There is no agent in the tab, only plain shells: it has no card on the Board, which tells of agents.
    /// It stays in the tab strip and in the sidebar.
    pub(super) shell: bool,
}

/// How the cards of the Board lie. A family is together: the card of the head, and under it the cards of the
/// tabs that it began (smaller, each saying how it stands itself), in the tray of the member of the family that most wants the person,
/// so that what asks is found where it always is. The keys go through the trays in this order, down a family from its head, and
/// `step_board` needs no other rule for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Laid {
    /// The tabs of each tray, in the order they are drawn: a family together, its head first, then the tabs that it began.
    pub(super) by_col: [Vec<usize>; 4],
    /// The tab that each tab stands under, when its card is one of a family (a tab that nothing else began, or that began others, is the
    /// head of its own).
    pub(super) under: Vec<Option<usize>>,
    /// The tabs that stand under each tab, in the order of their cards.
    pub(super) kids: Vec<Vec<usize>>,
    /// The tray that each tab is in by what it does itself, as its card says it (a card under a head can be in another tray than its
    /// head's).
    pub(super) own: Vec<Column>,
    /// Whether the card of each tab is one that calls for the person, as the sentence of the Board's button, the number on it and the head of
    /// the first tray count them: its tab asks or failed, or it wants a look (it ended unseen) and nothing of its family asks or failed. A
    /// card of a family that has one that asks, and that did no more than end unseen, is in the first tray only with the family.
    pub(super) calls: Vec<bool>,
    /// Whether each tab has a card on the Board: not a tab of plain shells, which tell of no agent (`Placed::shell`).
    pub(super) shown: Vec<bool>,
}

impl Laid {
    /// Whether the tab at `ix` has a card on the Board.
    pub(super) fn shows(&self, ix: usize) -> bool {
        self.shown.get(ix).copied().unwrap_or(false)
    }

    /// How many cards the Board has: the tabs that have an agent in them.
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
}

/// The number in the pill of a head: how many of the tray's cards are what the head says (`Laid::head`), and where the tray holds more cards
/// than that, `2 of 4`. The rest are there with their family and each of them says how it stands itself (`Face::word`), so the number is
/// one that can be checked against the cards under it, and no more words than that follow it (a head used to add `+2 manager's`).
pub(super) fn head_count(number: usize, cards: usize) -> String {
    if cards > number { tr_f!("{number} of {cards}", number = number, cards = cards) } else { number.to_string() }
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
#[cfg(test)]
pub(super) fn lay_out(tabs: &[Placed]) -> Laid {
    lay_out_waiting(tabs, &[])
}

/// `lay_out` with how long each tab has waited, in seconds (`waited[ix]`, 0 for a tab that has no place in it): of two cards that stand alike in the first tray, and under a head, the
/// one that has waited longest comes first (`needs_order`), and after that the order of the tabs.
pub(super) fn lay_out_waiting(tabs: &[Placed], waited: &[u64]) -> Laid {
    let count = tabs.len();
    let waited_of = |ix: usize| waited.get(ix).copied().unwrap_or(0);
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
        kin.sort_by_key(|&ix| (tabs[ix].stand, std::cmp::Reverse(waited_of(ix)), ix));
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
    // A family stands in the tray, and in the place of the order, of the member that most wants a look; of two families that stand alike in the first tray the one whose member
    // has waited longest comes first, and after that the order of the tabs.
    let mut families: Vec<(usize, Option<crate::activity::Stand>, std::cmp::Reverse<u64>, usize)> = (0..count)
        .filter(|&ix| under[ix].is_none() && shown(ix))
        .map(|top| {
            let members = || std::iter::once(top).chain(kids[top].iter().copied());
            let slot = members().map(|ix| slot_of(tabs[ix].column)).min().unwrap_or(0);
            let stand = members().map(|ix| tabs[ix].stand).min();
            let longest = members().filter(|&ix| Some(tabs[ix].stand) == stand).map(waited_of).max().unwrap_or(0);
            (slot, stand.filter(|_| slot == 0), std::cmp::Reverse(if slot == 0 { longest } else { 0 }), top)
        })
        .collect();
    families.sort();
    let mut by_col: [Vec<usize>; 4] = Default::default();
    for (slot, _, _, top) in families {
        by_col[slot].push(top);
        by_col[slot].extend(kids[top].iter().copied());
    }
    Laid { by_col, under, kids, own: tabs.iter().map(|placed| placed.column).collect(), calls, shown: (0..count).map(shown).collect() }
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
            Column::NeedsInput => tr!("Needs you"),
            // An agent works and a process runs (`words_running`): the lane was the one place that said Running for an agent.
            Column::Working => tr!(crate::words_running::AGENTS_WORKING.working),
            Column::ReviewReady => tr!("Review"),
            Column::IdleDone => tr!("Done"),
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
        let asks = (self.asking > 0).then(|| tr_n!(self.asking, "{n} tab needs you", "{n} tabs need you"));
        let looks = (self.review > 0).then(|| tr_f!("{} to review", self.review));
        match (asks, looks) {
            (None, None) => tr!("Nothing waits for you").to_string(),
            (Some(asks), None) => asks,
            (None, Some(looks)) => looks,
            (Some(asks), Some(looks)) => format!("{asks}, {looks}"),
        }
    }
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
                let mut term = terminal.term.lock();
                // A pane in copy mode whose history was let go of while nobody looked has its cursor put back inside the screen before the library reads the cell under it.
                crate::copy_mode::keep_in_grid(&mut term);
                thumb::Screen::of(&term, &theme.term)
            };
            Show::Screen(screen.picture(thumb::RUNS_PER_ROW))
        }
    };
    Art { rect, show, ended: terminal.exited.is_some() || terminal.lost }
}

/// The overview, while it is open.
pub(super) struct Overview {
    /// The card the keys are on: a tab's.
    cursor: usize,
    /// The tab in front when it was last looked at: when another comes to the front from somewhere else, it is over.
    front: usize,
    /// The overview as a whole: the arrows, Return and Esc are heard here, and it is its one stop of Tab (the cards are walked by the
    /// arrows, one at a time, and not by Tab).
    focus: FocusHandle,
    /// The Board's page, which goes sideways in a window too narrow for its three lanes.
    scroll: ScrollHandle,
    room: f32,
    /// How wide the window was at the last frame (design points): the Board is taken sideways by it, when the keys walk into a tray
    /// that is out of sight.
    width: f32,
    /// How many cards the last frame drew, for a script to see that a long lane is not drawn whole.
    drawn: Cell<usize>,
    /// What the Board has going while it is open: what it reads for its cards, and what their buttons are doing.
    board: board::Board,
    /// How the trays of the Board stand: which card the pointer is on, how far each is open, where each lay.
    inbox: trays::Inbox,
    /// The Automation that the first lane is kept to (`from_automation`): none shows every card. It lasts while this Board is open.
    from: Option<String>,
    /// What the header row says of that filter, as the last laying out of the Board found it (`Workspace::board_layout`): the header is drawn after the lanes and reads it here.
    chips: std::cell::RefCell<from_automation::FromChips>,
    /// What the person chose to see of the cards (`view_filter`): none chosen shows every card. It lasts while this Board is open, as the Automation filter does; a view that is kept (`sets`)
    /// is how a choice comes back another day.
    view: view_filter::View,
    /// What the header and the lanes say of that choice, as the last laying out of the Board found it (`Workspace::board_layout`): the header is drawn after the lanes and reads it here.
    seen: std::cell::RefCell<view_filter::Seen>,
    /// The list that chooses, while it is open (`view_menu`).
    menu: Option<view_menu::Menu>,
    /// The views that the person keeps under a name: read from their file when the Board opens, and made again from the file by each change that this window makes, since another window may have changed
    /// it meanwhile (`view_sets`).
    sets: view_sets::Views,
}

impl Overview {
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

/// How a tab stands, as its card tells it: what its panes are doing, which pane that is about, and the mark the title shows for it.
struct Stand {
    /// The mark of the agent of the pane in front, ringed by how it stands.
    disc: Option<Div>,
    /// What the panes do: what asks, else what failed, else what is at work.
    look: Option<rail::Look>,
    /// The pane that does it.
    pane: Option<PaneId>,
    /// A pane asks the person something: the outline of the card says so.
    asks: bool,
}

impl Workspace {
    pub(super) fn on_show_all_tabs(&mut self, _: &ShowAllTabs, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ShowAllTabs, window, cx);
    }

    /// Show the Board, from the key, the palette and the bar's button: the overview opens, and the same press puts it away.
    pub(super) fn toggle_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overview.is_some() {
            self.close_overview(window, cx);
        } else {
            self.open_overview(window, cx);
        }
    }

    /// `Review` in the head of a Thread's roster, once every helper it started has ended: the Board opens with the card of the tab that holds this Thread under the keys. That
    /// card heads the family and the Board keeps a family whole in one tray (`trays::lay_out`), so its helpers stand with it, each as its card says what it did. Nothing is
    /// drawn that the Board does not draw: a Board that is open is only taken to this family.
    pub(super) fn review_family(&mut self, chat: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, chat)) else {
            return;
        };
        if self.overview.is_none() {
            self.open_overview(window, cx);
        }
        if let Some(overview) = self.overview.as_mut() {
            overview.cursor = ix;
        }
        cx.notify();
    }

    /// The overview, open.
    pub(super) fn open_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.is_empty() {
            return;
        }
        let focus = cx.focus_handle().tab_stop(true);
        window.focus(&focus, cx);
        let sets = self.view_file().map(|file| view_sets::Views::load(&file)).unwrap_or_default();
        self.overview = Some(Overview {
            cursor: self.active,
            front: self.active,
            focus,
            scroll: ScrollHandle::new(),
            room: 0.0,
            width: 0.0,
            drawn: Cell::new(0),
            board: Default::default(),
            inbox: Default::default(),
            from: None,
            chips: Default::default(),
            view: Default::default(),
            seen: Default::default(),
            menu: None,
            sets,
        });
        cx.notify();
    }

    /// The overview is over: it is gone in the next frame, with nothing drawn on the way out, since a card was just picked and the person
    /// wants the tab.
    pub(super) fn end_overview(&mut self) {
        self.overview = None;
    }

    pub(super) fn close_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overview.is_some() {
            self.end_overview();
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// What a door of a panel or of a new tab (the bar's button, its key, the palette's line) does first: the Board that is open lies over the panes
    /// and the panels, so what opened under it read as a button that did nothing. It is put away, and the door does its own thing.
    pub(super) fn board_gives_way(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overview(window, cx);
    }

    /// What the top of the window stands on (fix441): the window's ground, and while the Board is open on the Glass the Board's own ground (`board_ground`). The strip, the bar and the heads at the top
    /// paint nothing of their own, so what the window is laid on IS their ground, and on the Glass it lets what is under the window through. The Board covers everything under the bar and shows none of
    /// that, so the one row it leaves uncovered read as a hole in it: with the Board open the header stands on the same solid ground and the two are one surface. Classic's ground is solid already and
    /// is left as it is. It is asked at each frame from the Board's open flag, as the Board's own layer is (`open_overview`, `close_overview`), so it goes with the Board and nothing stays set.
    pub(super) fn header_ground(&self) -> Hsla {
        if self.overview.is_some() && self.theme.glass { board_ground(&self.theme) } else { self.theme.window_ground() }
    }

    /// How far from the window's top edge the Board begins: under the first row, which it leaves uncovered (`bar_height`), unless that row is away at rest (`top_row_concealed`: the toolbar on hover
    /// or hidden, a bar that hides). The cards of such a window begin at the top edge and the row does not come while the Board covers the window, so a Board laid under it left a band of the Thread
    /// above its line, and no cross to close it by (`board_close_in_the_row`). It lies from the edge there, with its own line and its own cross.
    pub(super) fn board_top(&self) -> f32 {
        if self.top_row_concealed() { 0.0 } else { self.bar_height() }
    }

    /// The keyboard goes back into the overview, when one is open: what a form that came up over it does when it goes, so that the keys of the
    /// overview work at once and the frame that follows does not take the keyboard being in a pane for the person having moved on (the
    /// settling asks before each frame, so this is done in the same step that puts the form away). Whether there was one to go back to.
    pub(super) fn focus_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(overview) = self.overview.as_ref() else {
            return false;
        };
        let focus = overview.focus.clone();
        window.focus(&focus, cx);
        true
    }

    /// A card is taken: its tab comes to the front, and the overview is over.
    fn pick_card(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.end_overview();
        if ix < self.tabs.len() {
            self.select_tab_at(ix, window, cx);
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// The tab of a card is closed, and the overview stays, with the keyboard still in it.
    fn close_card(&mut self, ix: usize, repeated: bool, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        // A pinned tab asks first: the card stays until it is asked again (and not by the second click of a double click). An agent that works or waits asks with the card that names
        // it (`close_ask`), which the overview stays under, and whose `Close` ends the same way as this (`board_after_tab_closed`).
        let before = self.tabs.len();
        self.request_close_tab_with(ix, repeated, window, cx);
        if self.tabs.len() == before {
            return;
        }
        self.board_after_tab_closed(ix, window, cx);
    }

    /// The overview once the tab that stood at `ix` is gone (its card was middle-clicked, or the card that closing asked of an agent at work was answered `Close`): it stays, with the tab now in
    /// front as its front (another one reads as the person having moved on, `overview_left`), its keys on a card that is still there, and the keyboard back in it, which closing a tab gave to the pane
    /// in front. Nothing where no overview is open.
    pub(super) fn board_after_tab_closed(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (count, front) = (self.tabs.len(), self.active);
        let Some(overview) = self.overview.as_mut() else {
            return;
        };
        overview.front = front;
        if ix < overview.cursor {
            overview.cursor -= 1;
        }
        overview.cursor = overview.cursor.min(count.saturating_sub(1));
        let focus = overview.focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The keys of the overview: the arrows move, Return takes the card, Escape puts it away.
    pub(super) fn overview_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cursor) = self.overview.as_ref().map(|overview| overview.cursor) else {
            return;
        };
        // The list that chooses what the Board shows has the keys while it is open, and Esc puts it away and not the Board (`view_menu`).
        if self.view_menu_key(event, window, cx) {
            return;
        }
        let way = match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                self.close_overview(window, cx);
                return;
            }
            // The arrows and Return belong to the overview itself: a field over it that has the keyboard keeps them.
            _ if !self.overview.as_ref().is_some_and(|overview| overview.focus.is_focused(window)) => return,
            "enter" => {
                cx.stop_propagation();
                // A view that took every card off the Board leaves Return no card to take. One that took only the card the keys are on sends the keys to a card that is there, and the next
                // Return takes that one.
                let (view_stands, nothing_left) = self.overview.as_ref().map_or((false, false), |overview| {
                    let seen = overview.seen.borrow();
                    (seen.on(), seen.all_hidden())
                });
                if nothing_left {
                    return;
                }
                if view_stands {
                    let agents = self.agents(cx);
                    if !self.board_layout(&agents, cx).shows(cursor) {
                        self.view_seat(cx);
                        cx.notify();
                        return;
                    }
                }
                self.pick_card(cursor.min(self.tabs.len().saturating_sub(1)), window, cx);
                return;
            }
            // F opens the list of what the Board shows, bare: a field over the Board has the letter.
            "f" if !event.keystroke.modifiers.modified() => {
                cx.stop_propagation();
                self.view_menu_toggle(window, cx);
                return;
            }
            // N takes the keys to the next question that the Board shows and P to the one before it (`next_question`); neither answers.
            "n" | "p" if !event.keystroke.modifiers.modified() => {
                cx.stop_propagation();
                self.question_step(event.keystroke.key == "p", cx);
                return;
            }
            "left" => Way::Left,
            "right" => Way::Right,
            "up" => Way::Up,
            "down" => Way::Down,
            // H, J, K and L go where the arrows go, bare: with Cmd, Ctrl or Alt held they are other keys (Cmd-H hides the app).
            // They are the overview's only while it has the keyboard: a field over it (the palette) has the letters.
            "h" if !event.keystroke.modifiers.modified() => Way::Left,
            "l" if !event.keystroke.modifiers.modified() => Way::Right,
            "k" if !event.keystroke.modifiers.modified() => Way::Up,
            "j" if !event.keystroke.modifiers.modified() => Way::Down,
            _ => return,
        };
        cx.stop_propagation();
        let agents = self.agents(cx);
        let laid = self.board_layout(&agents, cx);
        // The Board goes through its three lanes, a family whole: left and right between the lanes, up and down inside one.
        let lanes = trays::lanes_of(&laid.by_col);
        let next = step_board(&lanes, cursor, way);
        // Where that card lies in its lane, for the lane to be scrolled to it.
        let place = self.overview.as_ref().and_then(|overview| self.lane_place(next, &lanes, &laid, &agents, overview.width, cx));
        if let Some(overview) = self.overview.as_mut() {
            overview.cursor = next;
            // The keys have moved it: that card is the one that is open, where the pointer is on none.
            overview.inbox.keyed.set(true);
            // A window that shows only part of the Board brings the lane of that card into sight, and the lane brings the card.
            if let Some((slot, top, bottom, content_h)) = place {
                overview.reveal_tray(slot);
                overview.reveal_in_lane(slot, top, bottom, content_h);
            }
        }
        cx.notify();
    }

    /// Looked at before each frame: whether it is to go on, and how the cards lie in the room there is.
    pub(super) fn overview_settle(&mut self, viewport: (f32, f32), window: &mut Window, cx: &mut Context<Self>) {
        // A name typed for a view that no choice makes any more is put away first (`view_menu`): its line is drawn in a row that a Board with nothing chosen does not have.
        self.view_name_needs_a_choice(window, cx);
        let (top, foot) = (self.board_top(), self.foot_kept());
        // A form of a task over the overview has the keyboard by right, and so has the card that closing a tab asks (`close_ask`): a middle click on the card of an agent at work raises it,
        // and it is drawn while what it asks about is there. So has the line that a view is named in, from the press on `Save this view` to Return or Esc: it is a focus that the frame before it did not draw, so
        // it is not yet a place inside the overview, and the keyboard there was taken for the person leaving the Board. Asked before the overview is borrowed, since it reads the tabs and the panes.
        let form_open = self.task.is_some() || self.close_ask_tab().is_some() || self.view_naming();
        // The room that the lanes have is what the plugins' band leaves (`trays_sections.rs`).
        let band_h = self.plugin_board_band_h((viewport.1 - top - foot).max(0.0), cx);
        let Some(overview) = self.overview.as_mut() else {
            return;
        };
        let now = widgets::now();
        // The palette has the keyboard when it is open; the keyboard gone somewhere else, or another tab in front by
        // a click on the strip, means the person has moved on.
        let moved_on = overview_left(self.palette.is_some(), overview.front == self.active, overview.focus.contains_focused(window, cx), form_open);
        if moved_on {
            self.overview = None;
            if self.palette.is_none() {
                cx.notify();
            }
            return;
        }
        overview.room = (viewport.1 - top - foot - band_h).max(0.0);
        overview.width = viewport.0;
        if !widgets::step_mode() && overview.inbox.moving(now) {
            window.request_animation_frame();
        }
        overview.cursor = overview.cursor.min(self.tabs.len().saturating_sub(1));
        // The Board reads, away from the window, what its cards say of the tabs' folders.
        self.board_keep(ship::branch::seen(window.is_visible()), cx);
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

    /// What each tab is called on the Board: the title that the tab strip says for it, and no second rule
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
        // With no filter: the number is how many things wait, whatever the open Board is reading of them.
        Alerts::of(&self.board_layout_with(agents, cx, None, None, false).0)
    }

    /// How the cards lie: into the four Kanban board columns (`NeedsInput`, `Working`, `ReviewReady`, `IdleDone`), with the family of an
    /// agent that began other tabs together under its head (`lay_out`), the first lane kept to the Automation that the open Board is filtered to (`from_automation`), and the cards that the
    /// person's view takes off left out (`view_filter`).
    fn board_layout(&self, agents: &[rail::Agent], cx: &gpui_kit::App) -> Laid {
        let wanted = self.overview.as_ref().and_then(|overview| overview.from.clone());
        let view = self.overview.as_ref().map(|overview| overview.view.clone());
        let (laid, chips, seen) = self.board_layout_with(agents, cx, wanted.as_deref(), view.as_ref(), true);
        if let Some(overview) = self.overview.as_ref() {
            *overview.chips.borrow_mut() = chips;
            *overview.seen.borrow_mut() = seen;
        }
        laid
    }

    /// `board_layout` for the filter `from` (none: every card) and the view `view` (none: every card), and what the header says of them, which is asked for only by a drawing of the Board (`chips`): the
    /// number on the bar's button reads neither. A filter for an Automation that has no card in the first lane any more is no filter: the lane would show nothing while other cards wait, and no chip
    /// would be left to let it go; and a choice of the view that no card has any more is let go of (`View::effective`) for the same reason.
    fn board_layout_with(
        &self,
        agents: &[rail::Agent],
        cx: &gpui_kit::App,
        from: Option<&str>,
        view: Option<&view_filter::View>,
        chips: bool,
    ) -> (Laid, from_automation::FromChips, view_filter::Seen) {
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
        // The Automations that made the cards of the first lane, for the filter; asked only while the Board is open and drawn.
        let mut placed = placed;
        let drawn = chips && self.overview.is_some();
        let chips = if drawn {
            let direct: Vec<Option<String>> = (0..placed.len()).map(|ix| if placed[ix].shell { None } else { self.automation_of_tab(ix) }).collect();
            let made_by: Vec<Option<String>> = (0..placed.len()).map(|ix| from_automation::made_by(&placed, &direct, ix)).collect();
            let names = from_automation::names_of(&placed, &made_by);
            let on = from_automation::effective(&names, from);
            if let Some(on) = on.as_deref() {
                from_automation::keep_from(&mut placed, &made_by, on);
            }
            from_automation::FromChips { names, on }
        } else {
            from_automation::FromChips::default()
        };
        // Of two cards that wait for the person alike, the one that has waited longest comes first (`needs_order`).
        let waited: Vec<u64> =
            placed.iter().enumerate().map(|(ix, tab)| super::needs_order::waited_secs(tab.stand, self.tab_waited_secs(ix, agents))).collect();
        // What the person chose to see (`view_filter`): asked for by a drawing of the Board only, so the bar's number is of the whole Board whatever the view is.
        let Some(view) = view.filter(|_| drawn) else {
            return (lay_out_waiting(&placed, &waited), chips, Default::default());
        };
        let facts: Vec<Option<view_filter::Facts>> = (0..placed.len()).map(|ix| (!placed[ix].shell).then(|| self.card_facts(ix, agents, cx))).collect();
        let (laid, seen) = view_filter::lay_out_under(view, &facts, &mut placed, |placed| lay_out_waiting(placed, &waited));
        (laid, chips, seen)
    }

    /// For how many seconds the agent of the tab at `ix` that asks, failed or finished has stood so, the longest of them (`rail::Agent::for_secs`); 0 where no agent of the tab does.
    fn tab_waited_secs(&self, ix: usize, agents: &[rail::Agent]) -> u64 {
        let Some(tab) = self.tabs.get(ix) else {
            return 0;
        };
        self.float
            .panes(tab)
            .into_iter()
            .filter_map(|id| agents.iter().find(|agent| agent.key == (self.machine.clone(), id)))
            .filter(|agent| matches!(agent.look, rail::Look::Waiting | rail::Look::Error | rail::Look::Done))
            .map(|agent| agent.for_secs)
            .max()
            .unwrap_or(0)
    }

    /// Whether the tab at `ix` has an agent in it, which is what gives it a card on the Board (S3-12: the owner chose
    /// agents only there; a plain shell stays in the strip and the sidebar). An agent is what `agents()` says it is, so a Terminal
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
        let program = |command: &str| command.split_whitespace().next().map(|word| crate::os_paths::last_part(word).to_string());
        let started = terminal.initial_command().and_then(program).is_some_and(|program| self.is_agent(&program));
        started
            || ((terminal.exited.is_some() || terminal.lost)
                && (terminal.chat().is_some()
                    || pane.shows_chat()
                    || terminal.is_tsp_active()
                    || terminal.status.is_some()
                    || terminal.process.as_deref().is_some_and(|process| self.is_agent(process))))
    }

    /// The whole overview: the panel over the panes, with the lanes of the Board in it.
    pub(super) fn render_overview(&self, viewport: (f32, f32), window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Some(overview) = self.overview.as_ref() else {
            return div().into_any_element();
        };
        let theme = self.theme;
        let top = self.board_top();
        // The Board lies between the first row at the top (none where it is away, `board_top`) and the bar at the foot, which it leaves to the person (`foot_kept`).
        let room = (viewport.1 - top - self.foot_kept()).max(0.0);
        let agents = self.agents(cx);
        // The sections that plugins add stand in a band under the lanes, and the lanes are laid in the room that it leaves (`trays_sections.rs`): none where no section was chosen.
        let band = self.plugin_board_band(viewport.0, room, window, cx);
        let band_h = band.as_ref().map_or(0.0, |(_, height)| *height);
        let (heads, body) = self.render_inbox((viewport.0, viewport.1 - band_h), overview, &agents, cx);
        // A card that has just begun to fade in was given its time in the pass above, and the settling before the frame could not know
        // it: the next frame is asked for here, until nothing is on its way.
        if !widgets::step_mode() && overview.inbox.moving(widgets::now()) {
            window.request_animation_frame();
        }
        // The Board in a window that cannot hold its three lanes goes sideways, and says so with a bar at its foot. Its lanes scroll up
        // and down by themselves (`trays::lane_cap` keeps each in the room there is), so its page goes sideways only.
        let sideways = trays::most_sideways(viewport.0) > 0.0;
        let area = div()
            .id("overview-scroll")
            .size_full()
            .overflow_y_hidden()
            .when(sideways, |area| area.overflow_x_scroll())
            .track_scroll(&overview.scroll)
            .child(body);
        let area = if sideways { widgets::scrolling_both(area, &overview.scroll) } else { widgets::scrolling(area, &overview.scroll) };
        // The header is a line of its own over the trays, and what scrolls goes under it, and under the heads of the Board's columns.
        let content = div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.inbox_header(viewport.0, cx))
            .children(heads)
            .child(area)
            .children(band.map(|(element, _)| element));
        // Lying from the window's top edge where the row is away, the Board covers the gutter that takes the window there (`host_edge_drag`), so it keeps one of its own. A press on it moves the
        // window and is not a press on the ground, which would put the Board away.
        let edge = self.host_edge_drag(window).map(|strip| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(design::GLASS_GUTTER))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(strip)
        });
        div()
            .id("overview")
            // Tab stays in the overview: its own stop, and round again. It must not leave it for the panes under the ground (the keys that
            // it hears then would close it, and the stops there are not in sight).
            .focus_trap("overview-trap", &overview.focus)
            .absolute()
            .top(px(top))
            .left_0()
            .w(px(viewport.0))
            .h(px(room))
            .occlude()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.overview_key(event, window, cx)))
            // The Board stands on the ground of the window, and nothing of the panes shows through. A press on that ground, between the trays
            // and beside them, puts it away (what is on it, a card, a tray, a head, the header, takes its own press and keeps it from here).
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_overview(window, cx)))
            .bg(board_ground(&theme))
            .child(content)
            .children(edge)
            // What puts the list of the Board's view away when the pointer is pressed anywhere else (`view_menu`).
            .children(self.view_menu_scrim(cx))
            .into_any_element()
    }

    /// The panes of `tab` as the cards of its stack on the Board: the pane that names the tab (`naming_pane`) in front, as it is in the strip (b1444) and in the vertical list (b1373),
    /// and the others behind it in the order of the layout. Not the pane that has the keyboard: where a page beside a Thread has it, that would put the page's neutral plus in front of
    /// the Thread the tab is called by (b1457).
    pub(super) fn card_badges(&self, tab: &Tab, agents: &[rail::Agent]) -> Vec<Badge> {
        let mut badges = self.badges(&self.float.panes(tab), agents);
        let naming = self.naming_pane(tab);
        badges.sort_by_key(|badge| badge.pane != naming);
        badges
    }

    /// How the tab at `ix` stands, as the list of tabs puts it: what asks, else what failed, else what is at work. The card tells it in its
    /// title.
    fn card_stand(&self, ix: usize, agents: &[rail::Agent]) -> Stand {
        let theme = self.theme;
        let badges = self.card_badges(&self.tabs[ix], agents);
        // What it asks, then what failed, then what is at work, as every list of agents puts them (`activity::rank`); of two alike the
        // pane in front, which the badges begin with. A failure that was seen is still what the card says (`trays::card_looks`).
        let looks: Vec<(PaneId, rail::Look)> = badges.iter().map(|badge| (badge.pane, badge.look)).collect();
        let stands = trays::card_looks(&looks, self.failed_pane(ix, agents));
        let look = stands.map(|(look, _)| look);
        // A Board card keeps its agent's result even after the tab's unread mark has cleared.
        let pane = stands.map_or_else(|| self.naming_pane(&self.tabs[ix]), |(_, pane)| pane);
        let status = badges.iter().find(|badge| badge.pane == pane).and_then(|badge| {
            let state = look.unwrap_or(badge.look);
            if !badge.unseen && state == rail::Look::Done && self.card_agent(pane, agents).is_some_and(|agent| agent.rests().is_some()) {
                return None;
            }
            crate::notify::marks::status_of_stop(state, true, badge.limit)
        });
        // The mark of a tab is a stack of cards in every look (`build147`, t3; m2), the Board's own square one (`mark::stack::BOARD`), and the colour of each card follows the rule of `tab_icon_colour` for its own pane:
        // the one that has the keyboard, which is not always the card in front (`stack_colours`, b1457).
        let colours = self.stack_colours(ix, &badges);
        let disc = (!badges.is_empty()).then(|| {
            let cards = mark::stack::stack(mark::stack::BOARD, badges.len(), |slot| match badges.get(slot.depth) {
                Some(badge) if slot.depth == 0 => pane_ring::tile(
                    slot.place, badge.tint, badge.face.clone(), status, theme, colours[0], false, ("board-foot-work", self.tabs[ix].id),
                ).into_any_element(),
                Some(badge) => widgets::brand_card_in(slot.place, badge.tint, badge.face.clone(), None, colours[slot.depth], theme).into_any_element(),
                None => div().into_any_element(),
            });
            // The stack has a name of its own: its box is as wide as the cards it holds, and a test reads how many (`stack_count_tests`, A621).
            let cards = probe::named(cards, move || format!("overview-stack-{ix}"));
            // The `+N` for the panes that the cards do not stand for, after the stack as the strip says it (`tab_stack::more_label`, b992); a tab that has a card for each of its panes has none.
            match mark::stack::more_words(mark::stack::BOARD, badges.len()) {
                Some(words) => div()
                    .flex()
                    .items_center()
                    .gap(px(controls::XS))
                    .child(cards)
                    .child(probe::named(super::tab_stack::more_label(words, theme), move || format!("overview-more-{ix}"))),
                None => cards,
            }
        });
        Stand { disc, look, pane: stands.map(|(_, pane)| pane), asks: look == Some(rail::Look::Waiting) }
    }

    /// What the overview says of itself, for a script: whether it is open, where the keys are, how many cards were drawn, how the lanes lie, and a
    /// line for each card.
    pub(super) fn overview_describe(&self, out: &mut String, cx: &gpui_kit::App) {
        let Some(overview) = &self.overview else {
            return;
        };
        out.push_str(&format!("overview: open, {} tabs, on card {}, drawn {}\n", self.tabs.len(), overview.cursor, overview.drawn.get()));
        let agents = self.agents(cx);
        // What the cards of the Board call each tab: the title that the strip says for it.
        let titles = self.tab_titles(&agents, cx);
        // How the Board lies: the tabs of each tray in the order they are drawn, a family together, its head first.
        let laid = self.board_layout(&agents, cx);
        // The Board says its three lanes with a family whole: the tabs to look over are the first of the lane of what is done.
        let lanes = trays::lanes_of(&laid.by_col);
        let trays: Vec<String> = lanes.iter().enumerate().map(|(slot, members)| format!("{} {:?}", trays::lane_column(slot).label(), members)).collect();
        out.push_str(&format!("overview trays: {}\n", trays.join(" | ")));
        // What the heads over the trays say of them, and what the sentence of the Board's button and the number on it say of the cards
        // that call for the person.
        let heads: Vec<String> = (0..trays::LANES)
            .map(|slot| {
                let (number, cards) = trays::lane_count(&laid, slot);
                head_as_drawn(trays::lane_column(slot), number, cards)
            })
            .collect();
        out.push_str(&format!("overview heads: {}\n", heads.join(" | ")));
        let alerts = Alerts::of(&laid);
        out.push_str(&format!("overview hint: {} (badge {})\n", alerts.words(), alerts.badge().unwrap_or_else(|| "none".to_string())));
        out.push_str(&format!("overview new: {}\n", self.board_new_word()));
        // A Board with no card at all (no agent in any tab) says it in each lane: three heads, each folded to its word and `nothing`.
        // A lane that the view took its cards off says `none match` and not `nothing` (`view_menu`).
        let hidden_in = |slot: usize| overview.seen.borrow().hidden.by_lane.get(slot).copied().unwrap_or(0);
        if laid.cards() == 0 {
            let words: Vec<String> = (0..trays::LANES).map(|slot| trays::folded_line_of(trays::lane_column(slot), hidden_in(slot))).collect();
            out.push_str(&format!("overview empty: {}\n", words.join(" | ")));
        }
        // A lane of the Board with no card, while the others have some, is a head with `nothing` after its word and nothing under it, as
        // it is drawn (a line of its own: the one above is for a Board with no card at all).
        if laid.cards() > 0 {
            let words: Vec<String> = lanes
                .iter()
                .enumerate()
                .filter(|(_, members)| members.is_empty())
                .map(|(slot, _)| trays::folded_line_of(trays::lane_column(slot), hidden_in(slot)))
                .collect();
            if !words.is_empty() {
                out.push_str(&format!("overview lane words: {}\n", words.join(" | ")));
            }
        }
        // What the Board's view chooses, what it takes off (and how many of those call for the person) and whether its list is open, once there is a choice or a view (`view_menu`).
        let seen = overview.seen.borrow();
        if seen.on() || seen.known.offers_choice() || overview.menu.is_some() {
            let list = overview.menu.as_ref().map_or(String::new(), |menu| format!(" | list open on row {}", menu.row));
            out.push_str(&format!(
                "overview view: {} | hidden {} (asking {}) of {} | lanes hidden {:?}{list}\n",
                seen.now.describe(),
                seen.hidden.cards,
                seen.hidden.asking,
                seen.cards,
                seen.hidden.by_lane
            ));
        }
        drop(seen);
        for ix in (0..self.tabs.len()).filter(|&ix| laid.shows(ix)) {
            // How the card stands, as its title and its foot say it: a failure that the person has seen is still `Failed`.
            let word = self.card_stand(ix, &agents).look.map(|look| format!(" [{}]", look.word())).unwrap_or_default();
            // The card of the Board is titled by what its agent was asked (`card_title_for`): the title that is drawn is the one that is said.
            let title = self.card_title_for(ix, &self.card_stand(ix, &agents), &agents, titles[ix].clone(), cx);
            out.push_str(&format!("  {} card {ix}: {title}{word}\n", if overview.cursor == ix { ">" } else { " " }));
            // What a card of the Board says under its title, in the words it uses, for a script to read.
            let column = self.tab_column(ix, &agents, cx);
            let glance = self.board_glance(ix, column, &self.card_stand(ix, &agents), &agents, overview, cx);
            out.push_str(&format!("      board: {}\n", glance.describe(column)));
            // The line of the task that the card was given (`-` when the card has only its filler).
            out.push_str(&format!("      told: {}\n", glance.told.as_deref().unwrap_or("-")));
            // What the Board's card says under its facts: `-` for a card that is done and has no words of its own.
            out.push_str(&format!("      said: {}\n", if glance.said.is_empty() { "-" } else { glance.said.as_str() }));
            out.push_str(&format!("      kin: {}, own tray {}\n", self.kin_words(ix, &laid, &agents), laid.own[ix].label()));
            // How a card of a family says it stands itself at the end of its title (`-` for a card in the tray of its own state).
            out.push_str(&format!("      word: {}\n", self.word_words(ix, &laid, &agents)));
            out.push_str(&format!("      foot: {}\n", self.foot_words(ix, &laid, &agents, cx)));
            // What the foot is set in: the colour of what asks for the person, or the quiet one (`FootInk`).
            out.push_str(&format!("      ink: {}\n", self.foot_ink_words(ix, &agents)));
            // Which file two Worktrees share, for a card that says `Same file as NAME` (no line for any other).
            if let Some(same) = self.session.same_file(self.card_pane(ix, &self.card_stand(ix, &agents))) {
                out.push_str(&format!("      detail: {}\n", steps::same_file_detail(&same.path)));
            }
            // The helpers of the Manager that are over, when this card is the last of its family and carries their block.
            if let Some(block) = self.closed_block(ix, &laid) {
                for line in block.describe() {
                    out.push_str(&format!("      {line}\n"));
                }
            }
        }
    }
}

/// Paints the miniature of a tab inside its hover card.
pub(super) fn hover_thumbnail(arts: Vec<Art>, theme: Theme) -> impl IntoElement {
    thumbnail(arts, theme)
}

/// The miniature of a tab, painted straight to the screen: the bars of text, the blocks, the cursor, over the pane's own
/// colour. Nothing is shaped, so a card is a few hundred rectangles.
fn thumbnail(arts: Vec<Art>, theme: Theme) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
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
    let (small, big) = (px(design::Form::Chip.corner().points()), px(design::Form::Card.corner().points()));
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
    fn a_pane_has_the_cards_corner_only_where_it_meets_the_cards_top_corners() {
        let (small, big) = (px(design::Form::Chip.corner().points()), px(design::Form::Card.corner().points()));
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
        // A cursor on no card (a plain shell, which has none, or past the end) snaps into the first non-empty column, onto its first card: any
        // arrow lands there (it was the second card of that column for Down: the step was taken from nowhere).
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
#[path = "overview/sentences_tests.rs"]
mod sentences_tests;

/// What puts a tab in Review, and so into the number on the Board's button.
#[cfg(test)]
#[path = "overview/review_tests.rs"]
mod review_tests;

/// The Board follows the pull request: when it is read, and where a card lies and what the bar counts as the answers come (`build144_board_follows_pr`, t3 and t5).
#[cfg(all(test, feature = "offscreen"))]
#[path = "overview/placing_window_tests.rs"]
mod placing_window_tests;

/// What a button of a card can be done by without the pointer, and the buttons that have no key and no word yet (owed, and named there).
#[cfg(test)]
#[path = "overview/acts_reach_tests.rs"]
mod acts_reach_tests;
