//! Putting an agent under a Manager by carrying its tab in the list of the tabs (`design5_drag_adopt`: the owner chose bb's way, 2026-10-20).
//!
//! A tab carried over a row either MOVES or ADDS. The top and the bottom fifth of a row are the gap between two rows: a thin line says
//! where the tab would stand, and a drop there only moves it, as it always did. The middle of a row whose tab holds a Manager adds the
//! tab's agent under that Manager, but not by passing over: the pointer has to stay in the middle for `HOLD` first (bb's
//! `NEST_HOVER_DELAY_MS`), so a quick drag across the list only reorders. Once it has stayed, the middle is wider (four fifths), so a hand
//! that wavers a little does not lose what it waited for. Over an agent that is no Manager the same hold offers to make it one and to
//! add the tab (the owner's YES to Make), and over what cannot take the tab the words say why. A refusal is words in the pill that
//! follows the pointer, never a dialog.
//!
//! The decision is plain functions here (`hook_of`, `landing`, `words_of`) with the time as a small state (`Over`: the row, how far down
//! it, since when), so that every cell of the design's table has a unit test. What the window does with them is the `impl Workspace`
//! further down: the facts it reads for a row (`hook_facts`), how a row looks while a tab is carried (`RowLook`: a line, a lit row, a
//! crown) and the pill that follows the pointer (`HookGhost`). Its tests, one for each moment, are in `tab_hook_tests.rs`.

use super::*;
use crate::design::{self, Surface as _};
use crate::family;
use crate::layout::{Place, Side};
use crate::tabs::lean::{self, Leaning, Plate, Tilt};
use crate::wire::PaneInfo;
use std::cell::RefCell;
use std::rc::Rc;
use crate::design::{Form, Shaped};

/// How long the pointer must stay in the middle of a row before a drop there adds the tab: bb's `NEST_HOVER_DELAY_MS`.
pub(super) const HOLD: Duration = Duration::from_millis(700);
/// How much of a row, at its top and at its bottom, is the gap between two rows (bb: the outer 20 %).
const EDGE: f32 = 0.20;
/// And once the hold is over, when the gap is narrower (bb: 10 %).
const EDGE_ARMED: f32 = 0.10;

/// Which part of a row the pointer is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Zone {
    /// The top or the bottom fifth: the place between two rows.
    Gap,
    /// The three fifths between them (four, once the hold is over).
    Middle,
}

/// The part of a row at `rel` (0 at its top, 1 at its bottom): the gap at either edge, and the middle between. `armed` is a hold that is over.
pub(super) fn zone(rel: f32, armed: bool) -> Zone {
    let edge = if armed { EDGE_ARMED } else { EDGE };
    if rel < edge || rel > 1.0 - edge { Zone::Gap } else { Zone::Middle }
}

/// The place that a tab ends at when it is dropped before the row `at` (`after` false) or after it, carried from the place `from`:
/// `move_tab` puts the tab at the place it is given, and the rows between shift to make room.
pub(super) fn landing(from: usize, at: usize, after: bool) -> usize {
    match (from < at, after) {
        (true, true) => at,
        (true, false) => at.saturating_sub(1),
        (false, true) => at + 1,
        (false, false) => at,
    }
}

/// What a row's tab holds that could lead the carried agent.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Target {
    /// A Manager: the agent goes under it.
    Lead(PaneId, SharedString),
    /// An agent that is no Manager yet: the hold offers to make it one and to add the agent under it.
    Plain(PaneId, SharedString),
    /// Nothing there that leads: a shell, or an agent that has ended.
    Other,
}

/// Why a drop on a row would add nothing. Each says it in a few words in the pill, and in a sentence at the foot of the window when the tab
/// is let go there all the same.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Why {
    /// The row's tab holds no agent.
    NotAgent,
    /// The agent in the row is no Manager, and this server cannot keep the mark that would make it one.
    NotManager,
    /// The carried agent is under this Manager already.
    Already { lead: SharedString, child: SharedString },
    /// The row's agent is under the carried one: it would be a circle.
    Circle { lead: SharedString, child: SharedString },
    /// A level too many for the settings: the carried agent leads agents of its own (`carried_leads`), or the Manager is under another one.
    TooDeep { lead: SharedString, levels: u32, carried_leads: bool },
    /// The row's Manager has as many helpers at work as the settings allow, or keeps open as many panes as they allow (`hook_full`: the number is
    /// the one that the server's own refusal would name).
    Full { lead: SharedString, count: u32 },
    /// The connection to the computer is being mended: nothing is asked of it now.
    Down,
}

impl Why {
    /// The few words of the pill.
    pub(super) fn words(&self) -> SharedString {
        match self {
            Why::NotAgent => tr!("Not an agent").into(),
            Why::NotManager => tr!("Not a Manager").into(),
            Why::Already { lead, .. } => tr_f!("Already under {lead}", lead = lead).into(),
            Why::Circle { lead, child } => tr_f!("{lead} is under {child}", lead = lead, child = child).into(),
            Why::TooDeep { carried_leads: true, .. } => tr!("A Manager cannot be added").into(),
            Why::TooDeep { lead, .. } => tr_f!("{lead} is under another Manager", lead = lead).into(),
            Why::Full { lead, count } => tr_n!(*count, "{lead} has {n} agent already", "{lead} has {n} agents already", lead = lead).into(),
            Why::Down => tr!("Reconnecting").into(),
        }
    }

    /// What the foot of the window says when the tab is let go over a row that refuses it: the same thing as a sentence, with where the
    /// settings are for the caps (as a Manager's own row says them, `family::refusal_note`).
    pub(super) fn note(&self) -> String {
        let said = |note: String| note.strip_prefix("refused: ").unwrap_or(&note).to_string();
        match self {
            Why::NotAgent => tr!("Not added: there is no agent in that tab").to_string(),
            Why::NotManager => tr!(super::managers::OLDER_SERVER_SHORT).to_string(),
            Why::Already { lead, child } => tr_f!("{child} is under {lead} already", child = child, lead = lead),
            Why::Circle { lead, child } => tr_f!("Not added: {lead} is under {child}", lead = lead, child = child),
            Why::TooDeep { lead, levels, .. } => tr_f!("Not added to {lead}: {}", said(family::refusal_note(&format!("max_depth = {levels}"))), lead = lead),
            Why::Full { lead, count } => {
                tr_f!("Not added to {lead}: {}", said(family::refusal_note(&format!("max_children, already started {count}"))), lead = lead)
            }
            Why::Down => tr!("Not added: reconnecting").to_string(),
        }
    }
}

/// What a drop on one row would meet, as far as the window can see it: the whole input of `hook_of` but the pointer.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Facts {
    /// The place of the carried tab in the list, and of the row.
    pub(super) from: usize,
    pub(super) at: usize,
    /// The row is the carried tab's own.
    pub(super) itself: bool,
    /// The pane that would go (the one with the keyboard in the carried tab) has an agent in it that runs.
    pub(super) carried_agent: bool,
    /// What the row's tab holds that could lead it.
    pub(super) target: Target,
    /// What would stop an add there, if anything.
    pub(super) block: Option<Why>,
}

/// What a drop on the row under the pointer does, and so what the row and the pill say.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Hook {
    /// The row is the carried tab's own, or a drop there would change nothing: no line, no words.
    Idle,
    /// The tab takes a place in the list: before the row under the pointer (`after` false) or after it.
    Move { after: bool },
    /// In the middle of a Manager's row, but not for long enough: a drop moves, and the pill says to hold. `line` says whether a move there
    /// would change anything, so that the line is not drawn at a place the tab is in.
    Holds { after: bool, line: bool, lead: SharedString },
    /// The same over an agent that is no Manager: the hold would make it one.
    HoldsMake { after: bool, line: bool },
    /// The hold is over: the agent goes under this Manager.
    Takes(PaneId, SharedString),
    /// The hold is over, over an agent that is no Manager: it is marked as one and the agent goes under it.
    Makes(PaneId, SharedString),
    /// A drop here adds nothing, and moves nothing; this says why.
    Refuses(Why),
}

impl Hook {
    /// Where the line of a move is drawn on the row: above it (`Some(false)`) or under it (`Some(true)`); none when nothing moves.
    pub(super) fn line(&self) -> Option<bool> {
        match self {
            Hook::Move { after } | Hook::Holds { after, line: true, .. } | Hook::HoldsMake { after, line: true } => Some(*after),
            _ => None,
        }
    }

    /// The row lights up and its crown is full: a drop adds the tab under it.
    pub(super) fn lights(&self) -> bool {
        matches!(self, Hook::Takes(..) | Hook::Makes(..))
    }
}

/// What the carried tab does at the pointer, from what is known and how far down the row it is. `armed` is a hold that is over.
pub(super) fn hook_of(f: &Facts, rel: f32, armed: bool) -> Hook {
    if f.itself {
        return Hook::Idle;
    }
    let after = rel >= 0.5;
    let line = landing(f.from, f.at, after) != f.from;
    let moves = || if line { Hook::Move { after } } else { Hook::Idle };
    // The gap only moves, and so does a tab that has no agent in it: there is nothing to add.
    if zone(rel, armed) == Zone::Gap || !f.carried_agent {
        return moves();
    }
    match (&f.target, &f.block) {
        // What is known at once is said at once: the agent is under this Manager already.
        (Target::Lead(..), Some(why @ Why::Already { .. })) => Hook::Refuses(why.clone()),
        (Target::Other, _) if armed => Hook::Refuses(Why::NotAgent),
        (_, Some(why)) if armed => Hook::Refuses(why.clone()),
        (Target::Other, _) | (_, Some(_)) => moves(),
        (Target::Lead(pane, lead), None) if armed => Hook::Takes(*pane, lead.clone()),
        (Target::Plain(pane, name), None) if armed => Hook::Makes(*pane, name.clone()),
        (Target::Lead(_, lead), None) => Hook::Holds { after, line, lead: lead.clone() },
        (Target::Plain(..), None) => Hook::HoldsMake { after, line },
    }
}

/// The words that the pill carries under the name of the tab for a state of the drop.
pub(super) fn words_of(hook: &Hook) -> Option<SharedString> {
    match hook {
        Hook::Idle => None,
        Hook::Move { .. } => Some(tr!("Move here").into()),
        Hook::Holds { lead, .. } => Some(tr_f!("Hold to add to {lead}", lead = lead).into()),
        Hook::HoldsMake { .. } => Some(tr!("Hold to make Manager").into()),
        Hook::Takes(_, lead) => Some(tr_f!("Add to {lead}", lead = lead).into()),
        Hook::Makes(..) => Some(tr!("Make Manager and add").into()),
        Hook::Refuses(why) => Some(why.words()),
    }
}

/// Where the pointer rests while a tab is carried over the list: the row, how far down it, and since when it has been in the middle of it.
/// The clock of the hold is this `since`: it starts when the pointer comes into the middle, goes when it leaves it, and a pointer that
/// moves about inside the middle keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Over {
    /// The id of the tab the row is of, which stays when the rows are shifted.
    pub(super) tab: u64,
    /// The place of that tab in the list.
    pub(super) at: usize,
    /// How far down the row the pointer is: 0 at its top, 1 at its bottom.
    pub(super) rel: f32,
    /// Since when the pointer has been in the middle of the row: none while it is in the gap.
    pub(super) since: Option<Instant>,
    /// The hold was over when the pointer last moved: the middle is wider from then on.
    pub(super) armed: bool,
}

impl Over {
    /// The pointer moved to `rel` down the row of `tab` (at `at`), when it had rested at `before`.
    pub(super) fn moved(before: Option<&Over>, tab: u64, at: usize, rel: f32, now: Instant) -> Over {
        let same = before.filter(|before| before.tab == tab);
        let was_armed = same.is_some_and(|before| before.armed_at(now));
        match zone(rel, was_armed) {
            Zone::Middle => {
                let since = same.and_then(|before| before.since).unwrap_or(now);
                Over { tab, at, rel, since: Some(since), armed: was_armed || now.saturating_duration_since(since) >= HOLD }
            }
            Zone::Gap => Over { tab, at, rel, since: None, armed: false },
        }
    }

    /// Whether the hold is over at `now`: it was, or the pointer has stayed in the middle for `HOLD` since.
    pub(super) fn armed_at(&self, now: Instant) -> bool {
        self.armed || self.since.is_some_and(|since| now.saturating_duration_since(since) >= HOLD)
    }
}

/// An add that was asked for from the list of the tabs (a drop on a row, or the line of a tab's menu), kept until the server answers. It is
/// what tells the answer from one that another door asked for (the pane's menu, the Sessions panel), which never moved a pane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Asked {
    /// The pane that goes under a Manager.
    pub(super) pane: PaneId,
    /// The Manager it goes under: none while the person is still picking it in the list that the menu line opened.
    pub(super) manager: Option<PaneId>,
    /// The drop made that agent a Manager a moment ago for this add, so an answer of no that names no reason takes the mark away again.
    pub(super) made: bool,
    /// The add is of a block of tabs carried together (`block_of`), whose agents are added one after the other: the answer for this one asks for the next.
    pub(super) block: bool,
    pub(super) at: Instant,
}

/// The tab that is being carried over the list, and where the pointer rests on it.
pub(super) struct Carry {
    /// The id of the carried tab.
    pub(super) tab: u64,
    /// The row the pointer is on, if it is on one.
    pub(super) over: Option<Over>,
    /// The `since` of the hold that a timer was started for, so that one hold has one timer.
    timer: Option<Instant>,
    /// A drag was going on when the carry began, so the carry is over when the drag is (`keep_sidebar_menu`). A carry that was told by
    /// hand, with no drag, is nobody's to end.
    pub(super) dragging: bool,
}

impl Carry {
    pub(super) fn new(tab: u64, dragging: bool) -> Self {
        Carry { tab, over: None, timer: None, dragging }
    }
}

/// The crown at the right of a row while a tab is carried over the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum Crown {
    #[default]
    None,
    /// A Manager that could take the carried tab.
    Faint,
    /// The row that a drop would add the tab under (or make a Manager of, and add it under).
    Full,
}

/// How a row of the list looks while a tab is carried over the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) struct RowLook {
    /// The line of a move: above the row (`Some(false)`) or under it (`Some(true)`).
    pub(super) line: Option<bool>,
    /// The row is lit: a drop adds the tab under it.
    pub(super) lit: bool,
    pub(super) crown: Crown,
}

/// What the pill that follows the pointer says under the name of the tab. The window writes it each time it draws the list and the pill
/// reads it when it is drawn, a moment later in the same frame: the pill is a view of its own that is handed no workspace.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Says {
    pub(super) words: Option<SharedString>,
    /// A refusal, which is said more quietly.
    pub(super) refuses: bool,
}

impl Says {
    pub(super) fn of(hook: Option<&Hook>) -> Says {
        Says { words: hook.and_then(words_of), refuses: matches!(hook, Some(Hook::Refuses(_))) }
    }
}

/// The words are shared between the window, which knows them, and the pill, which shows them.
pub(super) type Said = Rc<RefCell<Says>>;

/// What follows the pointer while a tab is carried over the list: the name of the tab as it was, and under it, in the quiet colour, what a drop
/// there would do. It stands to the lower right of the pointer, so that it never hides the row the pointer is over, which is what has to be read.
pub(super) struct HookGhost {
    label: SharedString,
    theme: Theme,
    /// Where in its row the tab was taken: the pill is put at the lower right of the pointer from there.
    grab: (f32, f32),
    says: Said,
    /// The list's box, when the pill is held with it (`held_in`).
    held: Option<crate::tabs::band::Reach>,
    /// How the pill leans while it is carried (`tabs::lean`, b3345): it is held at its near corner, which is the pointer's side of it, so it trails the pointer and swings back level when the
    /// pointer stops. None where motion is not shown, and then it is the plain pill, upright, as it always was.
    tilt: Tilt,
    /// Whether the tab would be torn out into a window of its own where the pointer is (`tab_tear.rs`): while it would be, the pill is the picture of that window.
    tears: Option<Rc<Cell<bool>>>,
    /// How far the picture of that window has grown from the pill.
    growth: crate::tabs::tear::Torn,
}

impl HookGhost {
    pub(super) fn new(label: SharedString, theme: Theme, grab: (f32, f32), says: Said) -> Self {
        HookGhost { label, theme, grab, says, held: None, tilt: Tilt::default(), tears: None, growth: crate::tabs::tear::Torn::default() }
    }

    /// The pill is the picture of a window of its own while `torn` says that the tab would be torn out where the pointer is.
    pub(super) fn tearing(mut self, torn: Rc<Cell<bool>>) -> Self {
        self.tears = Some(torn);
        self
    }

    /// The picture of the window that the tab would become, while it would be torn out where the pointer is; where it would not any more it shrinks back into the pill, and there is none.
    fn torn_picture(&mut self, window: &mut Window) -> Option<gpui_kit::AnyElement> {
        let torn = self.tears.as_ref().is_some_and(|torn| torn.get());
        let grown = self.growth.grown(torn, window)?;
        let view = window.viewport_size();
        let size = crate::tabs::tear::picture_size((crate::scale::design(f32::from(view.width)), crate::scale::design(f32::from(view.height))));
        let pill = crate::tabs::tear::Chip { size: (140.0, crate::tabs::HEIGHT + 4.0), corner: design::POP.corner().points() };
        Some(crate::tabs::tear::picture(self.label.clone(), &self.theme, pill, size, grown, (crate::scale::design(self.grab.0), crate::scale::design(self.grab.1))))
    }

    /// The pill stays with the list it was taken from (`tabs::band`, b3337): its near corner is never farther from the list's box than the band lets it be, however far the pointer goes.
    /// With no box (a list that has not been drawn) it is free, as it always was.
    pub(super) fn held_in(self, list: &ScrollHandle) -> Self {
        let view = list.bounds();
        self.held(crate::tabs::band::Reach::of_row(f32::from(view.origin.x), f32::from(view.origin.y), f32::from(view.size.width), f32::from(view.size.height)))
    }

    /// The same, with the box given.
    pub(super) fn held(mut self, reach: Option<crate::tabs::band::Reach>) -> Self {
        self.held = reach;
        self
    }
}

/// The sizes of what the ghost says: the tab's name, and the second line (what dropping it will do) with the height of the line it is set on.
const GHOST_LABEL: f32 = 12.5;
const GHOST_SAID: f32 = 11.0;
const GHOST_SAID_LINE: f32 = 14.0;

/// What the ghost is made of: a frame of step 1 (`design::POP`: the chip's corner, 12 across and `HALF` above and below, the one ring and the tight shadow) at least a tab and a
/// little more tall and at most 220 wide, its lines one over the other and in the middle. It carries the tab, so it has the chip's corner (the lifted tab of the strip,
/// `tabs::TabGhost`, has it too). It had 14 across and 5 above and below where it had a second line (build168, s8).
fn ghost_frame(theme: &Theme) -> gpui_kit::Div {
    div().elevated(theme, design::POP).min_h(px(crate::tabs::HEIGHT + 4.0)).max_w(px(220.0)).flex().flex_col().justify_center()
}

/// The same frame laid out the same (the step's room across and above and below, the least height, the most width, the lines one over the other and in the middle) with none of its paint:
/// the plate that it leans on is painted under what it holds (`lean::plate`), turned, and a clip to its box would cut what is turned.
fn ghost_lifted() -> gpui_kit::Div {
    div().px(px(design::POP.pad.across)).py(px(design::POP.pad.down)).min_h(px(crate::tabs::HEIGHT + 4.0)).max_w(px(220.0)).flex().flex_col().justify_center()
}

impl Render for HookGhost {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if let Some(picture) = self.torn_picture(window) {
            return picture;
        }
        let theme = self.theme;
        let Says { words, refuses } = self.says.borrow().clone();
        // The pill's near corner is where the pointer puts it (the drag's root is at the pointer less where the tab was taken, and the pill is a little down and across from there);
        // the band holds that corner, and the pill is moved by the difference.
        let at = window.mouse_position();
        let (across, down) = self.held.map_or((0.0, 0.0), |reach| {
            let want = (
                f32::from(at.x) - self.grab.0 + crate::scale::lens(self.grab.0 + 16.0),
                f32::from(at.y) - self.grab.1 + crate::scale::lens(self.grab.1 + 14.0),
            );
            let held = reach.hold(want, (0.0, 0.0));
            (crate::scale::design(held.0 - want.0), crate::scale::design(held.1 - want.1))
        });
        // What a script reads of the pill is its words, in its name.
        let name = format!("side-ghost-{}", probe::slug(words.as_deref().unwrap_or(""), || "plain".to_string()));
        let (left, top) = (self.grab.0 + 16.0 + across, self.grab.1 + 14.0 + down);
        let said_ink = if refuses { theme.text_faint } else { theme.text_dim };
        let pill = match self.tilt.lean(window) {
            None => ghost_frame(&theme)
                .relative()
                .left(px(left))
                .top(px(top))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(div().truncate().text_size(px(GHOST_LABEL)).text_color(theme.text).child(self.label.clone()))
                .children(words.map(|words| {
                    div().truncate().text_size(px(GHOST_SAID)).line_height(px(GHOST_SAID_LINE)).text_color(said_ink).child(words)
                })),
            // Leaning: the box is the one above, and the plate and the words are painted turned about the point the pill is held at (its near corner, in the window's own points).
            Some((degrees, pivot)) => ghost_lifted()
                .relative()
                .left(px(left))
                .top(px(top))
                .whitespace_nowrap()
                .child(lean::plate(Plate::of_step(&theme, design::POP), degrees, pivot, self.tilt.seen()))
                .child(div().min_w_0().text_ellipsis().text_size(px(GHOST_LABEL)).text_color(theme.text).child(Leaning::new(self.label.clone(), degrees, pivot)))
                .children(words.map(|words| {
                    div()
                        .min_w_0()
                        .text_ellipsis()
                        .text_size(px(GHOST_SAID))
                        .line_height(px(GHOST_SAID_LINE))
                        .text_color(said_ink)
                        .child(Leaning::new(words, degrees, pivot))
                })),
        };
        probe::named(pill, move || name).into_any_element()
    }
}

impl Workspace {
    /// The line of a move: two points of the quiet ink where the tab would stand, over the top edge of the row or under its bottom edge.
    pub(super) fn hook_line(ix: usize, after: bool, theme: Theme) -> gpui_kit::AnyElement {
        let line = div().absolute().left(px(8.0)).right(px(8.0)).h(px(2.0)).shaped(Form::Round).bg(theme.text_dim);
        let line = if after { line.bottom(px(-2.0)) } else { line.top(px(-2.0)) };
        probe::named(line, move || format!("side-line-{ix}")).into_any_element()
    }

    /// The crown at the right of a row: faint on a Manager that could take the carried tab, full (and a script's `side-crown-lit-N`) on the
    /// row that a drop would add it under.
    pub(super) fn hook_crown(ix: usize, crown: Crown, theme: Theme) -> gpui_kit::AnyElement {
        let full = crown == Crown::Full;
        let ink = if full { theme.text } else { theme.text_faint };
        let crown = div().absolute().right(px(10.0)).top_0().bottom_0().flex().items_center().child(glyph(assets::CROWN, controls::ICON_SMALL, ink));
        probe::named(crown, move || format!("side-crown-{}{ix}", if full { "lit-" } else { "" })).into_any_element()
    }

    /// The Manager in a tab that could lead the carried agent: the pane that has the keyboard first, then the others as they lie.
    fn lead_in(&self, row: &Tab) -> Option<PaneId> {
        std::iter::once(row.focused).chain(self.float.panes(row)).find(|pane| self.session.is_manager(*pane))
    }

    /// The names that the pill and the notes call two panes by.
    fn hook_names(&self, lead: PaneId, child: PaneId, cx: &gpui_kit::App) -> (SharedString, SharedString) {
        (SharedString::from(self.pane_name(lead, cx)), SharedString::from(self.pane_name(child, cx)))
    }

    /// How many levels of agents stand above `pane`, itself counted: the family as the window has it.
    fn levels_above(&self, pane: PaneId) -> u32 {
        let (mut levels, mut at) = (1, pane);
        for _ in 0..64 {
            match self.session.parent_pane(at) {
                Some(parent) if parent != at => {
                    levels += 1;
                    at = parent;
                }
                _ => break,
            }
        }
        levels
    }

    /// How many levels of agents stand under `pane`: none for one that began nothing.
    fn levels_below(&self, pane: PaneId, seen: &mut Vec<PaneId>) -> u32 {
        if seen.len() > 64 || seen.contains(&pane) {
            return 0;
        }
        seen.push(pane);
        self.session.children_of(pane).into_iter().map(|child| 1 + self.levels_below(child, seen)).max().unwrap_or(0)
    }

    /// What would stop the agent in `child` from going under the agent in `target`, as far as the window can see it: what the person is told
    /// before anything is asked, so that a Manager is never made for an add that is then refused. The server judges all the same (its caps
    /// are those of the computer it is on), and a refusal that comes after is dealt with where it is heard.
    fn hook_block(&self, child: PaneId, target: PaneId, cx: &gpui_kit::App) -> Option<Why> {
        let (lead, kid) = self.hook_names(target, child, cx);
        if self.session.parent_pane(child) == Some(target) {
            return Some(Why::Already { lead, child: kid });
        }
        if family::is_under(target, child, |id| self.session.parent_pane(id)) {
            return Some(Why::Circle { lead, child: kid });
        }
        if !self.session.serves_managers() {
            return Some(Why::NotManager);
        }
        if !matches!(self.session.condition(), crate::session::Condition::Up) {
            return Some(Why::Down);
        }
        let orchestration = &self.config.orchestration;
        let below = self.levels_below(child, &mut Vec::new());
        if self.levels_above(target) + below > orchestration.max_depth {
            return Some(Why::TooDeep { lead, levels: orchestration.max_depth, carried_leads: below > 0 });
        }
        if let Some(count) = self.hook_full(child, target, cx) {
            return Some(Why::Full { lead, count });
        }
        None
    }

    /// How many helpers stand in the way of `child` going under `target` when the caps on helpers are met, and none when they are not (fix94, t2).
    /// It is the server's own rule (`server::adoption_room`) over the panes that this window knows, so that the window counts as the server does:
    /// a Manager full of helpers that are done takes one more, and a shell or a pane that has ended takes no place. A pane that this window does
    /// not hold is not counted (the server, which knows it, judges all the same and says so in its words, `adoption_refused`), and an agent that
    /// has said nothing yet counts as at work, as it does there. Neither ceiling can be met by fewer panes than the smaller of `max_children`
    /// and the second ceiling, so a Manager with fewer than that costs this one count and nothing of the rail.
    fn hook_full(&self, child: PaneId, target: PaneId, cx: &gpui_kit::App) -> Option<u32> {
        let orchestration = &self.config.orchestration;
        let kids = self.session.children_of(target);
        if (kids.len() as u32) < orchestration.max_children.min(crate::server::open_ceiling(orchestration.max_children)) {
            return None;
        }
        let agents = self.agents(cx);
        let relation = |id: PaneId| {
            let terminal = self.panes.get(&id)?.terminal.read(cx);
            let key = (self.machine.clone(), id);
            Some(crate::server::Relation {
                id,
                parent: self.session.parent_pane(id),
                is_agent: agents.iter().any(|agent| agent.key == key),
                state: terminal.status.as_ref().map(|status| status.state),
                exited: terminal.exited,
            })
        };
        let carried = relation(child)?;
        let family: Vec<crate::server::Relation> =
            kids.into_iter().filter(|kid| *kid != child).filter_map(relation).chain(std::iter::once(carried.clone())).collect();
        crate::server::adoption_room(orchestration, &family, &carried, target).err().and_then(|said| crate::server::refusal_count(&said))
    }

    /// What a drop on the row at `at` would meet, for the tab with the id `carried`: the facts that `hook_of` is given.
    pub(super) fn hook_facts(&self, carried: u64, at: usize, cx: &gpui_kit::App) -> Option<Facts> {
        let from = self.tabs.iter().position(|tab| tab.id == carried)?;
        let row = self.tabs.get(at)?;
        // Tabs carried together as a block (`block_of`) have no one place in the list, so every drop beside a row is a move (`from` is no place of the list for `hook_of`'s `landing`) and a row of the
        // block itself is the block's own. Over a Manager's row they add their agents under it, as the agent of one tab is added (b4000): what stops the add is what stops every one of them.
        let block = self.block_of(carried);
        if block.len() > 1 {
            let itself = block.contains(&row.id);
            let agents = self.hook_agents(carried, cx);
            let lead = self.lead_in(row).filter(|_| !itself && !agents.is_empty());
            let (target, why) = match lead {
                Some(lead) => {
                    let whys: Vec<Option<Why>> = agents.iter().map(|agent| self.hook_block(*agent, lead, cx)).collect();
                    let stopped = whys.iter().all(Option::is_some);
                    (Target::Lead(lead, SharedString::from(self.pane_name(lead, cx))), whys.into_iter().next().flatten().filter(|_| stopped))
                }
                None => (Target::Other, None),
            };
            return Some(Facts { from: usize::MAX, at, itself, carried_agent: lead.is_some(), target, block: why });
        }
        let child = self.tabs[from].focused;
        let carried_agent = self.has_agent(child, cx);
        let itself = from == at;
        let target = |pane: PaneId, lead: bool| {
            let name = SharedString::from(self.pane_name(pane, cx));
            if lead { Target::Lead(pane, name) } else { Target::Plain(pane, name) }
        };
        let (target, block) = if itself || !carried_agent {
            (Target::Other, None)
        } else if let Some(lead) = self.lead_in(row) {
            (target(lead, true), self.hook_block(child, lead, cx))
        } else if let Some(plain) = std::iter::once(row.focused).chain(self.float.panes(row)).find(|pane| self.can_make_manager(*pane, cx)) {
            (target(plain, false), self.hook_block(child, plain, cx))
        } else {
            (Target::Other, None)
        };
        Some(Facts { from, at, itself, carried_agent, target, block })
    }

    /// What a drop does where the pointer rests now, whichever row that is.
    pub(super) fn hook_now(&self, cx: &gpui_kit::App) -> Option<Hook> {
        let carry = self.sidebar.carry.as_ref()?;
        let over = carry.over?;
        if self.tabs.get(over.at)?.id != over.tab {
            return None;
        }
        let facts = self.hook_facts(carry.tab, over.at, cx)?;
        Some(hook_of(&facts, over.rel, over.armed_at(widgets::now())))
    }

    /// How each row of the list looks now (by the place of its tab): nothing special unless a tab is carried. Every Manager that could take
    /// the carried agent has a faint crown at the right of its row; the row under the pointer has what its `Hook` says.
    pub(super) fn hook_looks(&self, here: Option<&Hook>, cx: &gpui_kit::App) -> Vec<RowLook> {
        let mut looks = vec![RowLook::default(); self.tabs.len()];
        let Some(carry) = self.sidebar.carry.as_ref() else { return looks };
        let Some(from) = self.tabs.iter().position(|tab| tab.id == carry.tab) else { return looks };
        let child = self.tabs[from].focused;
        let block = self.block_of(carry.tab);
        if block.len() > 1 {
            // Tabs carried together: a Manager that could take at least one of their agents has the crown.
            let agents = self.hook_agents(carry.tab, cx);
            for (ix, row) in self.tabs.iter().enumerate() {
                let takes = !block.contains(&row.id) && self.lead_in(row).is_some_and(|lead| agents.iter().any(|agent| self.hook_block(*agent, lead, cx).is_none()));
                if takes {
                    looks[ix].crown = Crown::Faint;
                }
            }
        } else if self.has_agent(child, cx) {
            for (ix, row) in self.tabs.iter().enumerate() {
                let takes = ix != from && self.lead_in(row).is_some_and(|lead| self.hook_block(child, lead, cx).is_none());
                if takes {
                    looks[ix].crown = Crown::Faint;
                }
            }
        }
        if let (Some(over), Some(hook)) = (carry.over, here)
            && let Some(look) = looks.get_mut(over.at)
        {
            look.line = hook.line();
            look.lit = hook.lights();
            if hook.lights() {
                look.crown = Crown::Full;
            }
        }
        looks
    }

    /// Whether the menu of a tab has the line that adds its agent under a Manager: the pane's own menu has it (a Manager that the agent is not
    /// under, and a server that can take the add), and the tab's has it by the same rule.
    pub(super) fn hook_line_ok(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        self.manager_lines(pane, cx).iter().any(|line| line.what == super::managers::ManagerDo::Adopt && line.why_not.is_none())
    }

    /// The line of the menu of a tab: the list of the Managers that the agent in `pane` could go under opens, and the one that is picked
    /// adds it as a drop on its row does, so that the pane stands beside it.
    pub(super) fn hook_pick(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.asked = Some(Asked { pane, manager: None, made: false, block: false, at: Instant::now() });
        self.pick_manager_for(pane, window, cx);
        // With no list opened (a note says there is no Manager) nothing waits for a pick.
        if self.pick.is_none() {
            self.sidebar.asked = None;
        }
    }

    /// A tab was let go over the row at `ix`: what the pointer last said about that row is what is done. A drop that no pointer was seen over
    /// (the drag began on this very row) is the old drop on a row.
    pub(super) fn hook_drop(&mut self, carried: &DraggedTab, ix: usize, cx: &mut Context<Self>) {
        let over = self.sidebar.carry.take().and_then(|carry| carry.over).filter(|over| over.at == ix);
        let hook = over.and_then(|over| {
            let facts = self.hook_facts(carried.id, ix, cx)?;
            Some(hook_of(&facts, over.rel, over.armed_at(widgets::now())))
        });
        // A tab that lands among the rows of a section is in that section from then on, and one that lands among the others is in none (`list_sections.rs`); a drop that does nothing changes nothing.
        let lands = !matches!(hook, Some(Hook::Idle | Hook::Refuses(_)));
        let row = self.tabs.get(ix).map(|tab| tab.id);
        // The tabs that follow the row into its section: the one that is carried, and where a block is added under a Manager, each of the block that has an agent in it.
        let followers: Vec<u64> = match hook {
            Some(Hook::Takes(..)) if self.block_of(carried.id).len() > 1 => {
                self.block_of(carried.id).into_iter().filter(|id| self.tabs.iter().find(|tab| tab.id == *id).is_some_and(|tab| self.has_agent(tab.focused, cx))).collect()
            }
            _ => vec![carried.id],
        };
        match hook {
            None => self.drop_tab_on(carried.id, ix, cx),
            Some(Hook::Idle) => {}
            // Where the hole of the list stood beside the row is where the tab goes (`list_gap.rs`); with no hole the row's own half says it, as the line did.
            Some(Hook::Move { after } | Hook::Holds { after, .. } | Hook::HoldsMake { after, .. }) => {
                let after = over.and_then(|over| self.hole_side(over.tab)).unwrap_or(after);
                self.drop_move(carried.id, ix, after, cx)
            }
            Some(Hook::Takes(manager, _)) => self.hook_adopt(carried.id, manager, false, cx),
            Some(Hook::Makes(plain, _)) => self.hook_make(carried.id, plain, cx),
            Some(Hook::Refuses(why)) => self.say_here(why.note(), true, cx),
        }
        if lands && let Some(row) = row {
            for tab in followers {
                self.follow_section_of(tab, row, cx);
            }
        }
    }

    /// The agent of the carried tab goes under the Manager in `manager`: the server is asked, and when it says yes the pane stands beside its
    /// Manager (`parent_heard`). Tabs carried together (`block_of`) are added one after the other: the window waits for one answer at a time, so the next
    /// agent is asked for when the server says that the one before it is under the Manager (`hook_next_of_block`, b4000).
    pub(super) fn hook_adopt(&mut self, tab: u64, manager: PaneId, made: bool, cx: &mut Context<Self>) {
        if self.block_of(tab).len() > 1 {
            for pane in self.block_agents(tab, manager, cx) {
                if self.hook_ask(pane, manager, made, true, cx) {
                    break;
                }
            }
            return;
        }
        let Some(pane) = self.tabs.iter().find(|found| found.id == tab).map(|found| found.focused) else { return };
        self.hook_ask(pane, manager, made, false, cx);
    }

    /// Asks for `pane` to go under `manager` on behalf of the list of the tabs (`block`: it is one agent of a block, and the next is asked for when this one is done), and says whether a request is
    /// out and waits for its answer.
    fn hook_ask(&mut self, pane: PaneId, manager: PaneId, made: bool, block: bool, cx: &mut Context<Self>) -> bool {
        self.sidebar.asked = Some(Asked { pane, manager: Some(manager), made, block, at: Instant::now() });
        self.adopt_under(pane, manager, cx);
        // A request that was not made (a note says why) has no answer to wait for.
        let out = matches!(self.adopting, Some((asked, lead, _)) if asked == pane && lead == manager);
        if !out {
            self.sidebar.asked = None;
        }
        out
    }

    /// The panes that have the keyboard in the tabs carried with `carried` (`block_of`), in the order of the list, where an agent runs in them: the ones that a block adds.
    fn hook_agents(&self, carried: u64, cx: &gpui_kit::App) -> Vec<PaneId> {
        let tabs: Vec<&Tab> = self.block_of(carried).into_iter().filter_map(|id| self.tabs.iter().find(|tab| tab.id == id)).collect();
        tabs.into_iter().map(|tab| tab.focused).filter(|pane| self.has_agent(*pane, cx)).collect()
    }

    /// The agents of the block of `carried` that could still go under `manager` as far as the window can see: the ones under it already and the ones that it has no room for are not.
    fn block_agents(&self, carried: u64, manager: PaneId, cx: &gpui_kit::App) -> Vec<PaneId> {
        self.hook_agents(carried, cx).into_iter().filter(|pane| self.hook_block(*pane, manager, cx).is_none()).collect()
    }

    /// The server says that `done`, which was added with the tabs that are carried together with its own, is under `manager`: the next agent of the block is asked for. The block is what is chosen still; a
    /// choice that was let go of has no next, and the adds that are over stay.
    fn hook_next_of_block(&mut self, done: PaneId, manager: PaneId, cx: &mut Context<Self>) {
        let Some(tab) = self.tab_of_pane(done).map(|at| self.tabs[at].id) else { return };
        for pane in self.block_agents(tab, manager, cx) {
            if self.hook_ask(pane, manager, false, true, cx) {
                break;
            }
        }
    }

    /// The carried agent goes under an agent that is no Manager yet, which the hold of the pointer made one. What the window can see would
    /// stop the add is looked at BEFORE the mark is made, and said in a note with nothing marked: a Manager is never made for an add that
    /// cannot be. (The server's own caps are the ones it may still refuse with: `adoption_refused` deals with that.)
    fn hook_make(&mut self, tab: u64, plain: PaneId, cx: &mut Context<Self>) {
        let Some(pane) = self.tabs.iter().find(|found| found.id == tab).map(|found| found.focused) else { return };
        if let Some(why) = self.hook_block(pane, plain, cx) {
            self.say_here(why.note(), true, cx);
            return;
        }
        self.mark_manager(plain, true, cx);
        // The mark that did not take has said why (`mark_manager`), and there is nothing to add the agent under.
        if self.session.is_manager(plain) {
            self.hook_adopt(tab, plain, true, cx);
        }
    }

    /// A request to add `pane` under `manager` is being made, by whichever door: if the list of the tabs asked for it, it is told apart from
    /// the requests of other doors, and is remembered with its Manager.
    pub(super) fn hook_asked(&mut self, pane: PaneId, manager: PaneId) {
        match self.sidebar.asked.as_mut() {
            Some(asked) if asked.pane == pane && asked.manager.is_none_or(|lead| lead == manager) => {
                asked.manager = Some(manager);
                asked.at = Instant::now();
            }
            _ => self.sidebar.asked = None,
        }
    }

    /// The server refused to add `pane` under `manager`: the add that the list of the tabs asked for is over. It says whether the drop made
    /// that Manager a Manager for this add.
    pub(super) fn hook_refused(&mut self, pane: PaneId, manager: PaneId) -> bool {
        self.sidebar.asked.take_if(|asked| asked.pane == pane && asked.manager == Some(manager)).is_some_and(|asked| asked.made)
    }

    /// The server says `pane` has a parent now: what `adoption_heard` says, and, for an add that the list of the tabs asked for (or a
    /// launched helper whose `News::Parent` arrived after `News::Appeared`), the pane stands beside its Manager as a pane that the
    /// Manager began does (`kids_beside`).
    pub(super) fn parent_heard(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let asked = self.sidebar.asked.filter(|asked| asked.pane == pane && asked.at.elapsed() < super::managers::ADOPT_WAIT);
        let ours = matches!(self.adopting, Some((who, _, _)) if who == pane);
        self.adoption_heard(pane, cx);
        if let Some(Asked { manager: Some(manager), block, .. }) = asked.filter(|_| ours) {
            if self.session.parent_pane(pane) == Some(manager) {
                self.sidebar.asked = None;
                // A block goes on with its next agent before anything moves: the tabs are the block's still.
                if block {
                    self.hook_next_of_block(pane, manager, cx);
                }
                self.stand_beside(pane, manager, window, cx);
            }
            return;
        }
        if !ours
            && pane >= crate::wire::LAUNCHED_FROM
            && self.tabs.iter().any(|tab| !tab.pinned && self.float.panes(tab) == [pane])
            && let Some(manager) = self.session.parent_pane(pane)
        {
            self.stand_beside(pane, manager, window, cx);
        }
    }

    /// Moves a pane that was added from the list of the tabs to stand beside its Manager, where `kids_beside` puts a pane that the Manager
    /// began: the first to the right of it, the second under the first, three panes in a tab at most, each with its room. Where there is none,
    /// the pane stays a tab of its own and the list shows it under its Manager, which is where it always stays while `helpers_open` is `tab`
    /// (`beside_its_parent` finds no place then). The Manager keeps the keyboard and the zoom it had, and the person keeps the tab that was
    /// in front, unless that was the one that went.
    fn stand_beside(&mut self, pane: PaneId, manager: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        // `beside_its_parent` reads which pane began the pane and which pane it is, and nothing else of what the server tells of it.
        let told = PaneInfo {
            id: pane,
            pid: 0,
            cols: 0,
            rows: 0,
            scrollback: 0,
            process: String::new(),
            cwd: None,
            title: None,
            exited: None,
            status: None,
            name: None,
            ports: Vec::new(),
            parent: Some(manager),
            children: Vec::new(),
            manager: false,
            tab: None,
            parked: false,
            mode: None,
            floating: false,
            restarted_from: None,
            heard_secs: None,
            wake_mode: None,
            thread: false,
            kept_secs: None,
        };
        let Some((into, target, axis)) = self.beside_its_parent(&told, window) else { return };
        let Some(from) = self.tab_of_pane(pane) else { return };
        let (lead_tab, in_front) = (self.tabs[into].id, self.tabs.get(self.active).map(|tab| tab.id));
        let zoomed = self.tabs[into].zoomed;
        let alone = self.float.panes(&self.tabs[from]).len() == 1;
        let side = match axis {
            Axis::Columns => Side::Right,
            Axis::Rows => Side::Down,
        };
        self.move_pane_to(pane, Some(into), Place::Beside(target, side), alone, window, cx);
        if let Some(ix) = self.tabs.iter().position(|tab| tab.id == lead_tab) {
            let tab = &mut self.tabs[ix];
            tab.focused = manager;
            tab.zoomed = zoomed.filter(|zoomed| tab.root.contains(*zoomed));
            self.active = in_front.and_then(|id| self.tabs.iter().position(|tab| tab.id == id)).unwrap_or(ix);
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// The pointer moved while the tab `carried` is carried, and `inside` says whether it is in the row of the tab `tab` (at `at` in the
    /// list), `rel` down it. Every row hears every move of a drag; only the one that holds the pointer says where it rests, and the row that
    /// had it says that it has gone. The hold ends by itself, so a timer draws the window once more when it does.
    pub(super) fn hook_over(&mut self, carried: u64, tab: u64, at: usize, inside: bool, rel: f32, cx: &mut Context<Self>) {
        let dragging = cx.has_active_drag();
        let carry = self.sidebar.carry.get_or_insert_with(|| Carry::new(carried, dragging));
        if carry.tab != carried {
            *carry = Carry::new(carried, dragging);
        }
        if !inside {
            if carry.over.is_some_and(|over| over.tab == tab) {
                carry.over = None;
                cx.notify();
            }
            return;
        }
        let now = widgets::now();
        let before = carry.over;
        let over = Over::moved(before.as_ref(), tab, at, rel, now);
        carry.over = Some(over);
        let shows = |over: &Over| (over.tab, over.at, over.rel >= 0.5, over.since.is_some(), over.armed);
        if before.as_ref().map(shows) != Some(shows(&over)) {
            cx.notify();
        }
        let Some(since) = over.since.filter(|_| !over.armed && carry.timer != over.since) else { return };
        carry.timer = Some(since);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOLD).await;
            let _ = this.update(cx, |this, cx| {
                let waiting = this.sidebar.carry.as_ref().and_then(|carry| carry.over).is_some_and(|over| over.since == Some(since));
                if waiting {
                    #[cfg(test)]
                    {
                        this.sidebar.hold_ends += 1;
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_hook_tests.rs"]
mod window_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// build168 s8: the ghost says its words in the sizes of the four of a floating thing: the tab's name 12.5 (it was 13) and the second line 11 on a line of 14 (it was 11.5 on 15).
    #[test]
    fn the_ghost_says_its_words_in_sizes_of_the_four() {
        use crate::design::frame_check::SIZES;
        for (what, size) in [("the name", GHOST_LABEL), ("the second line", GHOST_SAID)] {
            assert!(SIZES.contains(&size), "{what}: {size} is none of {SIZES:?}");
        }
        assert_eq!((GHOST_LABEL, GHOST_SAID, GHOST_SAID_LINE), (12.5, 11.0, 14.0));
    }

    /// build168 s8: the ghost of a tab that is carried is a frame of step 1 (`design::POP`: a control's corner, 12 across and `HALF` above and below, the one ring and the
    /// tight shadow), with a second line or without one, in every scheme. It is never lower than a tab and a little more.
    #[test]
    fn the_ghost_is_a_step_one_frame_in_every_scheme() {
        use crate::design::frame_check::{assert_frame, assert_room, themes, told};
        for (name, theme) in themes() {
            let style = told(&mut ghost_frame(&theme));
            assert_frame(&style, &theme, design::POP, name);
            assert_room(&style, (12.0, 12.0, 6.0, 6.0), name);
            assert_eq!(style.min_size.height, Some(px(crate::tabs::HEIGHT + 4.0).into()), "{name}: at least a tab and a little more");
        }
    }

    fn name(text: &str) -> SharedString {
        SharedString::from(text.to_string())
    }

    /// The facts of a tab carried from the place 3 over the row at 1 (a row above it), with an agent that runs.
    fn facts(target: Target, block: Option<Why>) -> Facts {
        Facts { from: 3, at: 1, itself: false, carried_agent: true, target, block }
    }

    fn lead() -> Target {
        Target::Lead(7, name("lead"))
    }

    fn plain() -> Target {
        Target::Plain(8, name("opencode"))
    }

    // A pointer at the upper half and at the lower half of the middle, and in the gap at either edge.
    const UPPER: f32 = 0.35;
    const LOWER: f32 = 0.65;

    // The line of the menu of a tab.

    #[test]
    fn the_menu_line_comes_after_mark_agent_when_there_is_a_manager_and_is_not_there_otherwise() {
        use super::super::sidebar::{tab_menu_items, with_hook_line, TabDo};
        let plain = tab_menu_items(false, false, false, true);
        assert_eq!(with_hook_line(plain.clone(), false), plain, "no Manager to add it to: the menu is as it was");
        let with = with_hook_line(plain.clone(), true);
        let labels: Vec<&str> = with.iter().map(|(label, _, _)| *label).collect();
        assert_eq!(&labels[..4], ["Rename tab", "Mark agent\u{2026}", "Add to manager\u{2026}", "Pin tab"]);
        assert_eq!(with[2], ("Add to manager\u{2026}", "adopt", TabDo::Hook));
        assert_eq!(with.len(), plain.len() + 1);
        // The keys of the lines stay what the scripts know them by: one each.
        let mut keys: Vec<&str> = with.iter().map(|(_, key, _)| *key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), with.len());
    }

    #[test]
    fn the_gap_is_the_top_and_the_bottom_fifth_and_a_hold_that_is_over_shrinks_it_to_a_tenth() {
        assert_eq!(zone(0.0, false), Zone::Gap);
        assert_eq!(zone(0.19, false), Zone::Gap);
        assert_eq!(zone(0.21, false), Zone::Middle);
        assert_eq!(zone(0.79, false), Zone::Middle);
        assert_eq!(zone(0.81, false), Zone::Gap);
        assert_eq!(zone(1.0, false), Zone::Gap);
        // Armed: the band between a tenth and a fifth belongs to the middle.
        assert_eq!(zone(0.09, true), Zone::Gap);
        assert_eq!(zone(0.15, true), Zone::Middle);
        assert_eq!(zone(0.85, true), Zone::Middle);
        assert_eq!(zone(0.91, true), Zone::Gap);
    }

    #[test]
    fn a_tab_lands_before_or_after_the_row_it_is_dropped_by() {
        // Carried down: before row 4 it ends at 3, after it at 4. Carried up from 6: before row 4 at 4, after it at 5.
        assert_eq!((landing(1, 4, false), landing(1, 4, true)), (3, 4));
        assert_eq!((landing(6, 4, false), landing(6, 4, true)), (4, 5));
        // Next to itself: the place it is in already.
        assert_eq!(landing(2, 3, false), 2);
        assert_eq!(landing(2, 1, true), 2);
        assert_eq!(landing(0, 0, false), 0);
    }

    // Moment 2, over a Manager.

    #[test]
    fn over_a_manager_at_once_a_drop_moves_and_the_pill_says_to_hold() {
        let f = facts(lead(), None);
        let upper = hook_of(&f, UPPER, false);
        assert_eq!(upper, Hook::Holds { after: false, line: true, lead: name("lead") });
        assert_eq!(upper.line(), Some(false));
        assert_eq!(words_of(&upper), Some(name("Hold to add to lead")));
        let lower = hook_of(&f, LOWER, false);
        assert_eq!(lower.line(), Some(true));
        assert!(!lower.lights());
    }

    #[test]
    fn over_a_manager_after_the_hold_the_row_lights_and_a_drop_adds() {
        let f = facts(lead(), None);
        let held = hook_of(&f, LOWER, true);
        assert_eq!(held, Hook::Takes(7, name("lead")));
        assert!(held.lights());
        assert_eq!(held.line(), None);
        assert_eq!(words_of(&held), Some(name("Add to lead")));
    }

    #[test]
    fn a_hold_that_is_over_keeps_the_band_between_a_tenth_and_a_fifth() {
        let f = facts(lead(), None);
        assert!(matches!(hook_of(&f, 0.15, true), Hook::Takes(..)));
        assert!(matches!(hook_of(&f, 0.85, true), Hook::Takes(..)));
        // A hold that is not over has it as the gap: the tab only moves.
        assert_eq!(hook_of(&f, 0.15, false), Hook::Move { after: false });
        assert_eq!(hook_of(&f, 0.85, false), Hook::Move { after: true });
    }

    #[test]
    fn a_manager_that_has_a_tab_as_its_neighbour_still_offers_the_hold_with_no_line() {
        // The carried tab is the row right under the Manager's: a move to the lower half of the Manager's row changes nothing.
        let f = Facts { from: 2, at: 1, ..facts(lead(), None) };
        let hold = hook_of(&f, LOWER, false);
        assert_eq!(hold, Hook::Holds { after: true, line: false, lead: name("lead") });
        assert_eq!(hold.line(), None);
        assert_eq!(words_of(&hold), Some(name("Hold to add to lead")));
        assert!(matches!(hook_of(&f, LOWER, true), Hook::Takes(..)));
        // And the gap there is nothing to say either.
        assert_eq!(hook_of(&f, 0.95, false), Hook::Idle);
    }

    // Moment 3, over what cannot take it.

    #[test]
    fn over_a_shell_a_drop_moves_until_the_hold_and_then_says_it_is_not_an_agent() {
        let f = facts(Target::Other, None);
        let passing = hook_of(&f, UPPER, false);
        assert_eq!(passing, Hook::Move { after: false });
        assert_eq!(words_of(&passing), Some(name("Move here")));
        let held = hook_of(&f, UPPER, true);
        assert_eq!(held, Hook::Refuses(Why::NotAgent));
        assert_eq!(words_of(&held), Some(name("Not an agent")));
        assert_eq!(held.line(), None);
        assert!(!held.lights());
    }

    #[test]
    fn over_an_agent_that_is_no_manager_the_hold_offers_to_make_it_one() {
        let f = facts(plain(), None);
        let passing = hook_of(&f, LOWER, false);
        assert_eq!(passing, Hook::HoldsMake { after: true, line: true });
        assert_eq!(words_of(&passing), Some(name("Hold to make Manager")));
        assert_eq!(passing.line(), Some(true));
        let held = hook_of(&f, LOWER, true);
        assert_eq!(held, Hook::Makes(8, name("opencode")));
        assert!(held.lights());
        assert_eq!(words_of(&held), Some(name("Make Manager and add")));
    }

    #[test]
    fn where_a_manager_cannot_be_made_the_hold_says_it_is_not_one() {
        let f = facts(plain(), Some(Why::NotManager));
        assert_eq!(hook_of(&f, LOWER, false), Hook::Move { after: true });
        let held = hook_of(&f, LOWER, true);
        assert_eq!(held, Hook::Refuses(Why::NotManager));
        assert_eq!(words_of(&held), Some(name("Not a Manager")));
    }

    #[test]
    fn the_carried_tab_itself_has_no_words_and_no_line() {
        let f = Facts { itself: true, ..facts(lead(), None) };
        for rel in [0.05, UPPER, LOWER, 0.95] {
            for armed in [false, true] {
                let hook = hook_of(&f, rel, armed);
                assert_eq!(hook, Hook::Idle);
                assert_eq!(words_of(&hook), None);
            }
        }
    }

    #[test]
    fn the_manager_that_the_agent_is_under_says_so_at_once_and_only_in_the_middle() {
        let why = Why::Already { lead: name("lead"), child: name("codex") };
        let f = facts(lead(), Some(why.clone()));
        let at_once = hook_of(&f, LOWER, false);
        assert_eq!(at_once, Hook::Refuses(why));
        assert_eq!(words_of(&at_once), Some(name("Already under lead")));
        assert_eq!(at_once.line(), None);
        assert!(matches!(hook_of(&f, LOWER, true), Hook::Refuses(Why::Already { .. })));
        // The gap is only a place to move to.
        assert_eq!(hook_of(&f, 0.05, false), Hook::Move { after: false });
    }

    #[test]
    fn a_manager_that_is_under_the_carried_agent_says_so_after_the_hold() {
        let why = Why::Circle { lead: name("lead"), child: name("codex") };
        let f = facts(lead(), Some(why.clone()));
        assert_eq!(hook_of(&f, LOWER, false), Hook::Move { after: true });
        let held = hook_of(&f, LOWER, true);
        assert_eq!(held, Hook::Refuses(why));
        assert_eq!(words_of(&held), Some(name("lead is under codex")));
    }

    #[test]
    fn the_settings_that_stop_an_add_are_said_after_the_hold() {
        let deep = facts(lead(), Some(Why::TooDeep { lead: name("lead"), levels: 1, carried_leads: true }));
        assert_eq!(words_of(&hook_of(&deep, LOWER, true)), Some(name("A Manager cannot be added")));
        let full = facts(lead(), Some(Why::Full { lead: name("lead"), count: 6 }));
        assert_eq!(words_of(&hook_of(&full, LOWER, true)), Some(name("lead has 6 agents already")));
        let down = facts(lead(), Some(Why::Down));
        assert_eq!(words_of(&hook_of(&down, LOWER, true)), Some(name("Reconnecting")));
        // Until then the tab only moves, with its line.
        for blocked in [deep, full, down] {
            assert_eq!(hook_of(&blocked, LOWER, false), Hook::Move { after: true });
        }
    }

    #[test]
    fn a_tab_with_no_agent_in_it_only_moves_wherever_it_is_held() {
        let f = Facts { carried_agent: false, ..facts(lead(), None) };
        for armed in [false, true] {
            assert_eq!(hook_of(&f, LOWER, armed), Hook::Move { after: true });
        }
        let plain_row = Facts { carried_agent: false, ..facts(plain(), None) };
        assert_eq!(hook_of(&plain_row, UPPER, true), Hook::Move { after: false });
    }

    // Moment 4, the gap.

    #[test]
    fn the_gap_never_adds_not_even_held() {
        let f = facts(lead(), None);
        for armed in [false, true] {
            assert_eq!(hook_of(&f, 0.02, armed), Hook::Move { after: false });
            assert_eq!(hook_of(&f, 0.98, armed), Hook::Move { after: true });
        }
        assert_eq!(words_of(&Hook::Move { after: true }), Some(name("Move here")));
    }

    #[test]
    fn a_move_that_would_change_nothing_shows_nothing() {
        // From 2 to just under the row 1 and just over the row 3: it stands where it stands.
        let up = Facts { from: 2, at: 1, ..facts(Target::Other, None) };
        assert_eq!(hook_of(&up, 0.95, false), Hook::Idle);
        let down = Facts { from: 2, at: 3, ..facts(Target::Other, None) };
        assert_eq!(hook_of(&down, 0.05, false), Hook::Idle);
        assert_eq!(hook_of(&down, 0.95, false), Hook::Move { after: true });
    }

    // The time.

    fn start() -> Instant {
        Instant::now()
    }

    #[test]
    fn the_hold_starts_when_the_pointer_comes_into_the_middle() {
        let t0 = start();
        let over = Over::moved(None, 5, 2, UPPER, t0);
        assert_eq!(over.since, Some(t0));
        assert!(!over.armed);
        assert!(!over.armed_at(t0 + HOLD - Duration::from_millis(1)));
        assert!(over.armed_at(t0 + HOLD));
        // In the gap there is no clock.
        let gap = Over::moved(None, 5, 2, 0.05, t0);
        assert_eq!(gap.since, None);
        assert!(!gap.armed_at(t0 + HOLD * 3));
    }

    #[test]
    fn moving_about_in_the_middle_keeps_the_clock_and_leaving_it_stops_it() {
        let t0 = start();
        let first = Over::moved(None, 5, 2, UPPER, t0);
        let later = Over::moved(Some(&first), 5, 2, LOWER, t0 + Duration::from_millis(300));
        assert_eq!(later.since, Some(t0));
        // Into the gap and back: a new hold.
        let gap = Over::moved(Some(&later), 5, 2, 0.05, t0 + Duration::from_millis(400));
        assert_eq!(gap.since, None);
        let back = Over::moved(Some(&gap), 5, 2, UPPER, t0 + Duration::from_millis(500));
        assert_eq!(back.since, Some(t0 + Duration::from_millis(500)));
        // Another row is another hold.
        let other = Over::moved(Some(&back), 6, 3, UPPER, t0 + Duration::from_millis(600));
        assert_eq!(other.since, Some(t0 + Duration::from_millis(600)));
    }

    #[test]
    fn a_hold_that_is_over_is_kept_in_the_wide_band_and_lost_in_the_gap() {
        let t0 = start();
        let first = Over::moved(None, 5, 2, UPPER, t0);
        // The pointer moves again after the hold, to 15 %: the middle is four fifths now.
        let armed = Over::moved(Some(&first), 5, 2, 0.15, t0 + HOLD);
        assert!(armed.armed);
        assert_eq!(armed.since, Some(t0));
        // Still there after a long time, still in the wide band.
        let still = Over::moved(Some(&armed), 5, 2, 0.12, t0 + HOLD * 4);
        assert!(still.armed);
        // Past the tenth it is the gap: the hold is gone, and a way back starts it again from nothing.
        let gap = Over::moved(Some(&still), 5, 2, 0.05, t0 + HOLD * 5);
        assert!(!gap.armed);
        assert_eq!(gap.since, None);
        let back = Over::moved(Some(&gap), 5, 2, 0.15, t0 + HOLD * 6);
        assert!(!back.armed);
        assert_eq!(back.since, None);
    }

    #[test]
    fn the_hold_is_found_over_by_the_clock_with_no_move_of_the_pointer() {
        // The pointer rests, so nothing calls `moved` again: `armed_at` tells it from the time that has gone.
        let t0 = start();
        let rest = Over::moved(None, 5, 2, LOWER, t0);
        let f = facts(lead(), None);
        assert!(matches!(hook_of(&f, rest.rel, rest.armed_at(t0 + Duration::from_millis(100))), Hook::Holds { .. }));
        assert!(matches!(hook_of(&f, rest.rel, rest.armed_at(t0 + HOLD)), Hook::Takes(..)));
    }
}
