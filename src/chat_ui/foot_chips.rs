//! The strip over the field, drawn (build125, `foot_stack_calm`; the rule of the row is `foot_row.rs`; one place for the pill and the chips since fix206, the owner's
//! way A of 2026-11-05; docked on the field since build326, his A948e of 2026-11-17: the chip `Files 1` lay across the field's border, over the arc of its corner and
//! against the circle of the `+`). What stood over the card as strips and pills, one above the other, is ONE strip that stands on the field's top edge, as Cursor docks the
//! bar of its changed files on the input: as wide as the field, its bottom edge the field's top edge, with no gap between them and nothing of it drawn over the field's
//! border. It holds the working line first (the pill, where the agent works), then the chips in the order of the row: `Plan 3/7`, `Agents 2`, `Queue 2`, `Files 3`, then the
//! three that say how the folder stands (the changes, the branch, the server). A press on a chip of the first four opens its card over it, which holds what its strip held
//! (the plan, the roster of the agents and the panes the Thread started, the queued lines, the offered files); the other three keep the action that their pill had, and the
//! last chip, where there is one, is what the agent left running (`Running 2`), whose press opens the list of its programs. The programs that the agent left running and their `Stop`
//! are the tray's, over the field (`tray.rs`), and the card lists them itself only where the tray does not stand, so that no program is said twice. The load of the Mac has no chip
//! (his A1085f: `Mac is busy` stood at the very end of every Thread's strip and told nobody what to do), and `Undo off` has none (fix227, the owner's
//! A612): nothing stands for them over the field or under it. One card is open at a time, a press away from it or Escape shuts it, and it stands over the strip and over the
//! Thread without taking any room from either. Over the ONE row that has a `+` (his A1037g, 2026-11-20) the first chip of the strip stands on the row's two axes (`row_axes`): the middle of
//! its dot over the middle of the `+`'s disc and its words where the words of the field begin, a chip with no dot having its words on the second; over the stacked card, and over a row that
//! cannot attach, the strip stands where it stood.
//!
//! The pill and the chips stand in ONE place whatever the strip holds: it is absolute on the field's top edge, as wide as the field with 8 points kept at each end, and the
//! pill is its first thing, so the pill stands where it stood when a chip comes (it was a lip on the edge while no chip was there, and then jumped into a row of its own
//! above the card, with air under it and a different left side). The strip is `STRIP` high, Cursor's line of one point and row of 26: a chip with the same air over it and under
//! it, between the strip's own line and the field's. It has the field's own ground, round corners at the top and square ones at the bottom, and a line of one point on its top and
//! on its two sides, none at the bottom, for the field's own top edge is the line that parts the two. The field's corners at the top are square while the strip is drawn
//! (`Foot::docked`), so that they are ONE block with no notch where they meet. A count chip has no fill of its own (his A1013c, 2026-11-19, the third word about the strip: a
//! band as tall as the one-row field that held ONE small filled chip read as a second empty row): it is a word of the quiet ink on the strip's ground, as Cursor's `N Files` is,
//! and a box shows only under the pointer and while its card is open (`chip_fill`, `chip_wash`, `chip_ink`). The Thread asks something (`ask_dock`): nothing stands on the
//! edge then, and while a list of what can be named is up (`held_back`) the strip is not drawn but keeps its room, as it did. The strip is drawn after the field and the card
//! that a chip opens before it (`Foot`), so that the keyboard goes through the card's stops before it reaches the field, as it did when the row stood over the card in the tree.
//!
//! The card of the agents is the one that is the OPEN STATE of its chip, a tab (`boxed_card`): it stands on the strip with no gap, as wide as it, in the field's own fill
//! and round at its top, with the strip's line along its top and its sides, and the strip under it has no top line and no round corners while it is open, so that card,
//! strip and field are one block. The chip `Agents N` counts every helper that was started, the ones that are over too, and has ONE dot, the state of the one that
//! most wants a look (`foot_row::agents_dot`). The cards of the other chips float over the strip a little above it, with a frame of their own.
//!
//! The strip has no motion of its own and no height in the flow, so the box of the list keeps its height and the room under the end of the Thread is never asked to give
//! anything up (`rest.rs`, `Room::give_up`): a chip that comes or goes moves no row, in a pane with room and in one without. It lies over the last points of the Thread's
//! own room under its end (`END`, which is no less than `STRIP`, 27), and the strips that stand over the field in the flow (the tray of what runs, the notice of another branch, the line
//! that goes on after a restart) are given `STRIP` more under them while it is there (`lift`). (When the row was in the flow it took its height from the box of the list in
//! the frame in which its first chip came and gave it back in the frame in which its last went, and a pane without room rose by that height in a glide.)

use super::cursor::Acts;
use super::foot_row::{self, Chip, Dot, Facts, Hold, Kind, PlanFacts, Row, Slot};
use super::*;
use std::cell::Cell;
use std::rc::Rc;

/// The most that a card is tall, and the least: it scrolls inside itself above the first, and gives up at the second where the pane has no more room.
const CARD_MOST: f32 = 360.0;
const CARD_LEAST: f32 = 96.0;

/// What the Thread keeps of the row between frames.
#[derive(Default)]
pub(super) struct FootHold {
    /// Which card is open over the row.
    pub hold: Hold,
    /// Where the row was drawn at the last frame: a press on it is a chip's own, and does not shut the card as a press away from it does.
    row_at: Rc<Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
}

/// What the plan's chip needs of the plan (`ChatView::plan_strip`): how far it has come, whether the agent holds a goal, and its card where it is open.
pub(super) struct PlanLook {
    pub facts: Option<PlanFacts>,
    pub goal: bool,
    pub card: Option<AnyElement>,
}

/// What the foot gives back to the composer: two pieces of the tree, because they stand in two places of it. The strip is drawn AFTER the field; the card that a chip
/// has open is drawn BEFORE it, as the row was, so that the stops of the Tab key in it (the offered files) stay what Shift+Tab reaches first from the field (the order of
/// the screen: they are over it). They stand in the same box (`spot`), so the card is over the strip all the same.
pub(super) struct Foot {
    /// The strip on the field's top edge: none where there is neither the working line nor a chip.
    pub line: Option<AnyElement>,
    /// The card that a chip has open, over the strip: none where no card is open.
    pub card: Option<AnyElement>,
    /// Whether the strip is drawn on the field (it is not where a list of names holds it back): the corners at the top of the field, and of the band that stands in its place
    /// where the program ended, are square then, for the strip has the round ones.
    pub docked: bool,
    /// Whether the room of the strip is kept though none is drawn: a card whose chip stands aside, with no other chip to hold, stands on the field's top edge (`aside`), and what
    /// stands over the field in the flow stays where it was when the card came.
    pub reserved: bool,
}

/// How tall the strip is: the box of the working line (`CHIP`, 26, which is the height of the row of Cursor's bar) and the point of the strip's own edge (its `border: 1px`).
/// A chip (`PILL`, 24) stands in the middle of what is under that edge, with a point of air over it and under it, between the strip's line and the field's. It was `CHIP + 2`
/// (28, a point and a half of air), a band 64 per cent of the one-row field's 44 that read as a second row; this is 61 per cent. The Thread keeps `END` clear under its end, which
/// is as much as the strip is high, so the strip lies over the last of that air and never over a row.
pub(super) const STRIP: f32 = CHIP + 1.0;

/// How far in from each end of the strip the first and the last of what it holds stand: 8, the `4px 8px` of the toggle that opens the list in Cursor's bar (it was 12, which kept
/// the box of a filled chip level with the `+`; a chip with no box at rest stands by its words, and its box under the pointer must still lie inside the strip's round corner of
/// 14). The planner is given the strip's room less this at both ends.
pub(super) const STRIP_SIDE: f32 = S2;

/// The two axes of the one row that has a `+`, for the strip over it (his A1037g: the strip's dot, its words, the `+` and the words of the field were four left edges and are two): the middle of
/// the `+`'s disc (its box is `field::SIDE` in and `field::CONTROLS` wide), and where the words of the field begin (the box of the text begins a `slots::GAP` after the `+`'s box, and the kit
/// leaves `field::KIT_SIDE` of its own inside it).
pub(super) fn row_axes() -> foot_row::Axes {
    foot_row::Axes { mark: field::SIDE + field::CONTROLS / 2.0, words: field::SIDE + field::CONTROLS + slots::GAP + field::KIT_SIDE }
}

/// What a count chip is filled with where it stands, at rest or open. At rest nothing: it is a label, as Cursor's `N Files` is, and a grey box laid on a band that is as tall as
/// itself reads as a button put there and not as a word on a line (his A1013c); the fill of a picked choice while its card is open (`foot_toggle`).
pub(super) fn chip_fill(theme: &Theme, open: bool) -> Option<gpui_kit::Hsla> {
    open.then(|| design::selected(theme, Tone::Raised))
}

/// What the box of a count chip is filled with while the pointer is on it: the wash of a hover, which is the box that a press takes, and the picked step where the chip is
/// open (a pointer on it does not take that away).
pub(super) fn chip_wash(theme: &Theme, open: bool) -> gpui_kit::Hsla {
    if open { design::selected(theme, Tone::Raised) } else { design::hover(theme, Tone::Raised) }
}

/// The ink of the words of a count chip: the quiet ink of the Thread (`dim`, the one that the working line beside it is set in; Cursor's `--cursor-icon-secondary`) at rest, and
/// the text's own while the pointer is on it or its card is open (Cursor: the label's opacity goes from .8 to 1).
pub(super) fn chip_ink(theme: Theme, lit: bool) -> gpui_kit::Hsla {
    if lit { theme.text } else { dim(theme) }
}

/// What lights a chip, as the rows that are pointed at in the rest of the window are lit: the fill of a picked choice while its card is open (`chip_fill`); the wash of a hover, which comes up over
/// the pointer's arrival and goes down over its leaving where the chip is not open and motion is wanted (`controls::fade_hover`, ending on `chip_wash`, the recipe's own colour), and which is laid
/// at once where the chip is open (it is the picked step under the pointer) or motion is not wanted; and the words in the full ink under the pointer. The chip is given its corners first and its
/// children after: the wash is laid by a first child that lies under them.
fn lit_chip(chip: gpui_kit::Stateful<Div>, theme: Theme, open: bool) -> gpui_kit::Stateful<Div> {
    let pointed = chip_ink(theme, true);
    let chip = chip.when_some(chip_fill(&theme, open), |chip, fill| chip.bg(fill));
    if open || !widgets::moves() {
        chip.hover(move |style| style.bg(chip_wash(&theme, open)).text_color(pointed)).pressed_tone(&theme, Tone::Raised)
    } else {
        chip.eased_hover_press_tone(&theme, Tone::Raised).hover(move |style| style.text_color(pointed))
    }
}

/// What the chips were told to wear in the frames drawn since `forget_chips`, by their names: the ink of the words at rest, the ink under the pointer and the fill at rest. The test
/// platform draws no picture and GPUI keeps the colour of a word to itself, so what a window test can read of a chip's words is what `count_chip` handed over (b2898; as the icons of
/// `controls` do: `pictures_drawn`).
#[cfg(test)]
pub(super) type Drawn = std::collections::BTreeMap<String, (gpui_kit::Hsla, gpui_kit::Hsla, Option<gpui_kit::Hsla>)>;

#[cfg(test)]
thread_local! {
    static CHIPS: std::cell::RefCell<Drawn> = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// The chips drawn since `forget_chips`, for a test.
#[cfg(test)]
pub(super) fn chips_drawn() -> Drawn {
    CHIPS.with(|chips| chips.borrow().clone())
}

/// Forgets what the chips were told, so that a test reads only the frames it draws next.
#[cfg(test)]
pub(super) fn forget_chips() {
    CHIPS.with(|chips| chips.borrow_mut().clear());
}

/// The place of the strip: ONE box that stands on the field's top edge, as wide as the field and `STRIP` high, so that its bottom edge is the field's top edge. It is
/// absolute, so it takes no room from the field or from the Thread.
fn spot() -> Div {
    div().absolute().top(px(-STRIP)).left_0().right_0().h(px(STRIP))
}

/// The place of a card that has no strip under it: the field's top edge, with no height, so that the card that stands in it ends on that edge.
fn on_the_field() -> Div {
    div().absolute().top_0().left_0().right_0().h(px(0.0))
}

/// The strip over the field: its place, with the field's own fill (`fill`: the field's ground, and the step back that it takes while the agent works, `field::working`, so that the two are
/// one block of one tone), round at the top and square at the bottom, and its edge, a line of one point on its top and on its two
/// sides (none at the bottom: the field's own top edge is the line that parts the two), drawn first and so under what the strip holds. What it holds stands `STRIP_SIDE` in
/// from each end, a gap apart, in the middle of what is under the edge. A press on it is its own and not one on the row of the Thread that lies under it, as a press on
/// the way back to the latest is (a wheel goes on to the list). `joined` is the strip while the card of the agents is open on it (`boxed_card`): square at the top, with
/// no line there, for the card's own top and sides are the line then.
fn line(fill: gpui_kit::Hsla, edge: gpui_kit::Hsla, joined: bool) -> Div {
    let strip = spot().pt(px(1.0)).px(px(STRIP_SIDE)).flex().items_center().gap(px(foot_row::GAP)).bg(fill).block_mouse_except_scroll();
    let ring = div().absolute().top_0().left_0().size_full().border_l_1().border_r_1().border_color(edge);
    if joined {
        // The card of the agents stands on it and is the open state of this tab: the strip has no top line and no round corners then, for the card's own sides come
        // down into its sides, and its own bottom edge is still the field's top line. It keeps the point at its top, so that its chips do not move.
        strip.child(ring)
    } else {
        strip.rounded_t(px(design::R_PANEL)).child(ring.rounded_t(px(design::R_PANEL)).border_t_1())
    }
}

/// The working line in its place in the line: the first thing of it, which gives way to the chips (they never shrink) and is cut by its own `overflow_hidden`.
/// The row keeps `PILL_LEAST` of the line for it (`foot_row::plan`), so it has that wherever the chips fit; where even `+N` does not fit beside that (a pane of
/// 200 points: the line is 144 wide, the two need 162) it gives way further, and `+N` stays on the card, not over its right side.
fn pill_slot(pill: AnyElement) -> Div {
    div().flex().min_w_0().child(pill)
}

/// The colour of a dot on a chip: the tokens for dots.
pub(super) fn dot_ink(dot: Dot, theme: Theme) -> gpui_kit::Hsla {
    match dot {
        Dot::Waiting => theme.waiting,
        Dot::Danger => theme.danger,
        // How work is told everywhere (`Theme::working`), and what a helper that is over is (`mark::Status::Unseen`'s dot).
        Dot::Working => theme.working(),
        Dot::Done => theme.done,
    }
}

impl ChatView {
    /// What the chip `Agents` is told of the helpers: how many the card lists, the ones that are over too (the subagents of the roster while it is shown, and every pane
    /// that this Thread started and that is still open), how many of them are at work, whether one asks or failed, and whether a start was refused by the caps.
    fn agents_facts(&self, family: &super::family_bar::FamilyCounts, cx: &App) -> foot_row::AgentsFacts {
        let (subs, subs_running, subs_failed) = self.subagents_standing(cx);
        foot_row::AgentsFacts {
            started: subs + family.open,
            running: subs_running + family.running,
            asks: !family.asking.is_empty(),
            failed: subs_failed || family.failed,
            refused: family.refused,
            run: family.run,
            run_waits: family.run_waits,
        }
    }

    /// The chip `Agents` as the row plans it now, its words and its dot: what a test reads of the tab that the card is the open state of.
    #[cfg(test)]
    pub(super) fn agents_chip(&self, cx: &App) -> Option<(String, Option<Dot>)> {
        let agents = self.agents_facts(&self.family_counts(cx), cx);
        foot_row::chips(&Facts { agents, ..Facts::default() }).into_iter().find(|chip| chip.kind == Kind::Agents).map(|chip| (chip.text, chip.dot))
    }

    /// A press on a chip, or on the head of a card, or the key of the plan: the card of the slot opens, and the one that was open goes; a press on the
    /// open one shuts it.
    pub(super) fn foot_toggle(&mut self, slot: Slot, cx: &mut Context<Self>) {
        self.pills.foot.hold.toggle(slot);
        cx.notify();
    }

    /// Shuts the card that is open over the row, and says whether one was.
    pub(super) fn foot_close(&mut self, cx: &mut Context<Self>) -> bool {
        let was = self.pills.foot.hold.close();
        if was {
            cx.notify();
        }
        was
    }

    /// Whether the card of the plan is open over the row, for a test.
    #[cfg(test)]
    pub(super) fn strip_open(&self) -> bool {
        self.pills.foot.hold.is_open(Kind::Plan)
    }

    /// Which card is open over the row, for a test.
    #[cfg(test)]
    pub fn foot_open(&self) -> Option<&'static str> {
        match self.pills.foot.hold.open()? {
            Slot::Chip(kind) => Some(kind.probe()),
            Slot::More => Some("chat-foot-chip-more"),
        }
    }

    /// Keeps the memory of the queued lines (`queue_moves`) as of this frame where the card of the queue is not up to look at it: a line that went while
    /// the card was shut is not played when the card opens.
    fn queue_watch(&self, cx: &App) {
        let (rows, _) = self.queued_lines(cx);
        let summaries: Vec<String> = rows.iter().map(|(_, text, files)| queued_summary(text, files.len())).collect();
        self.queue_moves.borrow_mut().look(&summaries, widgets::now(), widgets::moves());
    }

    /// The strip over the field for this frame: the working line and the chips of the row after it, on the field's top edge, or none where there is neither, and the
    /// card that a chip has open. `asking` is whether the Thread asks the person something in a card of its own (nothing else stands over the field then),
    /// `working` whether the agent is at work, `field_is_there` whether there is a field to add to (a Thread that ended has a band in its place), `axes` the two axes
    /// of the one row that the first chip of the strip stands on (none where the card is stacked or has no `+`: the strip stands where it stood), `pill` the working line.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn foot(&mut self, asking: bool, working: bool, field_is_there: bool, axes: Option<foot_row::Axes>, pill: Option<AnyElement>, window: &mut Window, cx: &mut Context<Self>) -> Foot {
        // What is not drawn is not named: a script draws frame after frame and never clears what it knows, so the card that was shut, and the chips that stood
        // in the card of `+N` or are folded behind it, are named again only by the frame that draws them.
        forget_named("chat-foot-chip-");
        forget_named("chat-foot-first-");
        forget_named("chat-foot-card");
        // The rows are drawn after this, and read it: the way out of a failed turn is the card from here, not a button on its line.
        self.draws_foot.set(true);
        // What the pills say, and what the plan says, in this order: each says which card of the Thread it stands for (`spans.watch`), and the first to
        // say it is the one that is asked.
        let mut acts = self.pills_above(working, cx);
        let plan = self.plan_strip(self.pills.foot.hold.is_open(Kind::Plan) && !asking, cx);
        let family = self.family_counts(cx);
        let agents = self.agents_facts(&family, cx);
        let queued = self.queued_lines(cx).0.len();
        let files_up = self.pills.foot.hold.is_open(Kind::Files) && !asking;
        let (files, error) = self.offered(field_is_there, files_up, window, cx);
        let facts = Facts {
            plan: plan.facts,
            goal: plan.goal,
            agents,
            // The card of a side that is out of sight leaves its chip, which says how its answer stands (b2677).
            side: self.side_standing(cx),
            queued,
            files: files.len(),
            error: error.is_some(),
            changes: acts.changes.as_ref().map(|(words, _)| words.clone()),
            ports: acts.ports.as_ref().map(|(words, _)| words.clone()),
            running: self.running_count(cx),
            asking,
        };
        // The room is the strip's: the field's width (the pane without the sides of the composer, and no wider than the column) less the `STRIP_SIDE` that the strip
        // keeps at each end.
        let (pane, list) = self.rail.read(cx).room().unwrap_or((column_guess(), 480.0));
        let room = pane.min(column_cap()) - 2.0 * self.column_margin() - 2.0 * STRIP_SIDE;
        // Over the one row the first chip is put on the row's axes (`foot_row::lead`), which takes room from the strip: the planner is given what is left. Where the working line leads the strip it is the line
        // and not a chip that is first, and nothing is moved.
        let lead = axes.filter(|_| pill.is_none()).map_or(foot_row::Lead::NONE, |axes| foot_row::lead(foot_row::chips(&facts).first(), axes, STRIP_SIDE));
        let row = foot_row::plan(&facts, room - lead.extra(), pill.is_some().then_some(foot_row::PILL_LEAST));
        self.pills.foot.hold.keep(&row);
        // The list of what can be named stands over the field, where the card would: the card is shut, and the line is held back (not drawn, with its room
        // kept, so that nothing moves) for as long as the list is up. What is being typed is what is looked at.
        let held_back = self.offering.is_some();
        // A helper's own ask (Allow once, Reject, a question with its well and Send) is what the person has to answer, so it is not left behind the chip: the card
        // of the agents opens by itself in the frame in which the ask comes, in the place of a card that was open. What he does with the card is his: shut, it stays
        // shut for that ask. The Thread's own question stands over the field and wins (`asking`), as the list of names does (`held_back`): the ask opens its card
        // when they are gone.
        if self.pills.foot.hold.ask(&family.asking, &row, asking || held_back) {
            self.family_list_open();
        }
        if held_back {
            self.pills.foot.hold.close();
        }
        let open = self.pills.foot.hold.open();
        // The keyboard is among the lines of the queue only while their card is up with lines in it and the lines' handle has the keyboard: when any of it is gone (the card was shut, the lines were taken up,
        // the keyboard went elsewhere) the walk is over, and a keyboard that the card's handle still has goes back to the field.
        if self.queue_walk.is_some() && (open != Some(Slot::Chip(Kind::Queue)) || queued == 0 || !self.queue_focus.is_focused(window)) {
            self.queue_walk = None;
            if self.queue_focus.is_focused(window) {
                self.focus.focus(window, cx);
            }
        }
        // What is not drawn is not named: a script's `ctl` must not find a control where it was.
        if open != Some(Slot::Chip(Kind::Agents)) {
            forget_named("chat-subagents-");
            forget_named("chat-subagent-");
            forget_named("chat-family-");
        }
        if open != Some(Slot::Chip(Kind::Queue)) {
            forget_named("chat-queued-");
            self.queue_watch(cx);
        }
        if open != Some(Slot::Chip(Kind::Files)) {
            forget_named("chat-suggest-");
        }
        if open != Some(Slot::Chip(Kind::Running)) {
            forget_named("chat-running-");
        }
        // A hidden box is measured all the same, so the probe is told that it is drawn at nothing: that is how a test and a script see that it is not
        // there to be pressed.
        let opacity = if held_back { 0.0 } else { 1.0 };
        // The edge of the strip is the one that the field has at rest, so that the two are one block.
        let edge = composer_border_colors(self.active_mode_tone(cx), self.theme).0;
        // And its fill is the field's, which steps back while the agent works.
        let fill = field::working::fill_of(self.theme, working);
        // The way out of a turn that failed stands over the field of itself, as the card of a chip does, in the place that a card has. It gives way to what the person asks
        // for: the card that a chip opens, the Thread's own question and the list of names; it is there again when they are gone (`error_card`).
        let error_card = if asking || held_back { None } else { self.error_card(cx) };
        if row.is_empty() {
            forget_named("chat-foot-");
            acts.forget_unplaced();
            // The working line alone is the strip, in the place that it has with chips: the first thing of it, `STRIP_SIDE` in from the field's left side.
            let line = pill.map(|pill| crate::probe::with_opacity(opacity, (0.0, 0.0), line(fill, edge, false).when(held_back, |line| line.invisible()).child(pill_slot(pill))));
            let docked = line.is_some() && !held_back;
            let card = error_card.map(|card| spot().child(self.card_shell(vec![card], list, cx)).into_any_element());
            return Foot { line, card, docked, reserved: false };
        }
        // The card of the agents, which is the open state of its chip: it is asked for before the chips are drawn, for what it holds says whether its chip stands aside.
        let agents_card: Option<Vec<AnyElement>> = if open == Some(Slot::Chip(Kind::Agents)) {
            Some(self.subagents_roster(cx).into_iter().chain(self.family_bar(window, cx)).collect::<Vec<AnyElement>>()).filter(|parts| !parts.is_empty())
        } else {
            None
        };
        let boxed = agents_card.is_some();
        // A card whose head is the name that its chip is (`Agents 1` and the head `1 agent started`; `Plan 2/5` and the head `Plan 2/5`) is the open state of that chip: while the
        // card stands the chip does not, and the press on the head shuts the card. The room of the chip stays, so that the chips beside it do not move; and a strip that has no
        // other chip is not drawn, the card ending on the field's top edge. The cards of the other chips have heads that say other words than their chips (`Queue 2` and `2 Queued`,
        // `Running 1` and `Left running by the agent`, `Goal` and `Goal · Active`, `Files 3` and no head) and the chip stays beside them, lit.
        let aside = if boxed {
            Some(Kind::Agents)
        } else if open == Some(Slot::Chip(Kind::Plan)) && plan.card.is_some() && facts.plan.is_some() {
            Some(Kind::Plan)
        } else {
            None
        };
        let alone = aside.is_some() && pill.is_none() && row.more.is_none() && row.chips.iter().all(|chip| Some(chip.kind) == aside);
        // The first chip of the strip is the one that its dot and its words are named for (`chat-foot-first-mark`, `chat-foot-first-words`): where the working line leads the strip the
        // first thing of it is the line, and no chip is the first.
        let leads = pill.is_none();
        let chips: Vec<AnyElement> = row
            .chips
            .iter()
            .enumerate()
            .map(|(ix, chip)| {
                let first = (leads && ix == 0).then_some(lead);
                if aside == Some(chip.kind) { self.chip_aside(chip, first) } else { self.chip_element(chip, open == Some(Slot::Chip(chip.kind)), first, &mut acts, cx) }
            })
            .collect();
        let more = row.more.map(|more| self.more_chip(more, open == Some(Slot::More), cx));
        let body: Option<Vec<AnyElement>> = match open {
            Some(Slot::Chip(Kind::Plan)) => plan.card.map(|card| vec![card]),
            Some(Slot::Chip(Kind::Agents)) => agents_card,
            Some(Slot::Chip(Kind::Queue)) => self.queued_strip(cx).map(|strip| vec![strip]),
            Some(Slot::Chip(Kind::Files)) => self.suggestions_card(files, error, cx).map(|card| vec![card]),
            Some(Slot::More) => Some(vec![self.more_card(&row, &mut acts, cx)]),
            // What the agent left running lists its programs, each with its Stop (`running_card.rs`).
            Some(Slot::Chip(Kind::Running)) => Some(vec![self.running_card(cx)]),
            // The three that say how the folder stands have no card of their own: their press is what their pill did.
            Some(Slot::Chip(_)) | None => None,
        };
        // A piece that the row did not take, and the card of `+N` did not either, was not drawn: the names inside it are not to be believed (b708).
        acts.forget_unplaced();
        // The card of the agents stands on the strip as one box with it (`boxed_card`), and the strip is joined to it. The cards of the other chips float over the strip as
        // they always did.
        let body = body.or_else(|| error_card.map(|card| vec![card]));
        // The card is in a box that is the strip's place, so that it stands over the strip as it stood over the row; it is no part of the strip, which is drawn after
        // the field (see `Foot`). Where the strip is not drawn the box has no height and stands on the field's top edge.
        let card = body.map(|parts| {
            let shell = if boxed { self.boxed_card(parts, list, fill, edge, cx) } else { self.card_shell(parts, list, cx) };
            let place = if alone { on_the_field() } else { spot() };
            place.child(shell).into_any_element()
        });
        if alone {
            // The strip is not drawn, so it is not known to be where it was: a press away from the card is a press away from all of it.
            self.pills.foot.row_at.set(None);
            forget_named("chat-foot-row");
            return Foot { line: None, card, docked: boxed, reserved: true };
        }
        let at = self.pills.foot.row_at.clone();
        let row_el = line(fill, edge, boxed)
            .id("chat-foot-row")
            .when(held_back, |row| row.invisible())
            // Where the strip is, so that a press on it is not taken for one away from the card.
            .child(gpui_kit::canvas(move |bounds, _, _| at.set(Some(bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
            // The working line is the first thing of it, and gives way before a chip is folded, down to what it can still say.
            .children(pill.map(pill_slot))
            .children(chips)
            .children(more);
        let row_el = named(row_el, || "chat-foot-row".to_string());
        Foot { line: Some(crate::probe::with_opacity(opacity, (0.0, 0.0), row_el)), card, docked: !held_back, reserved: false }
    }

    /// The chip of a card that stands (`aside` in `foot`): its room and nothing else. It is as wide as it was, with the words that were in it and the lead that it had as the first
    /// chip, so that the chips beside it stay where they stood; it is not drawn, has no name and takes no press.
    fn chip_aside(&self, chip: &Chip, first: Option<foot_row::Lead>) -> AnyElement {
        let theme = self.theme;
        let lead = first.unwrap_or(foot_row::Lead::NONE);
        let dot = chip.dot.map(|dot| div().flex_none().child(widgets::dot(dot_ink(dot, theme), foot_row::DOT)));
        div()
            .flex_none()
            .h(px(PILL))
            .ml(px(lead.before))
            .px(px(foot_row::SIDE))
            .flex()
            .items_center()
            .gap(px(lead.gap))
            .text_size(px(foot_row::LABEL))
            .invisible()
            .children(dot)
            .child(SharedString::from(chip.text.clone()))
            .into_any_element()
    }

    /// One chip of the row: a count that opens its card (`Plan 3/7`, `Agents 2`, `Queue 2`, `Files 3`), or the pill that says how the folder stands, which
    /// keeps its own press and its own names inside a box that is the chip's name. `first` is where the chip stands where it is the first thing of the strip (`foot_row::lead`): none for every other.
    fn chip_element(&self, chip: &Chip, open: bool, first: Option<foot_row::Lead>, acts: &mut Acts, cx: &mut Context<Self>) -> AnyElement {
        let piece = |taken: Option<AnyElement>| div().flex_none().children(taken);
        let kind = chip.kind;
        match kind {
            Kind::Plan | Kind::Agents | Kind::Side | Kind::Queue | Kind::Files | Kind::Running => self.count_chip(chip, open, first, cx),
            Kind::Changes => named(piece(acts.changes.take().map(|(_, element)| element)), move || kind.probe().to_string()).into_any_element(),
            Kind::Ports => named(piece(acts.ports.take().map(|(_, element)| element)), move || kind.probe().to_string()).into_any_element(),
        }
    }

    /// A chip that opens a card: a label 24 high (`PILL`) with its words at `LABEL` in the quiet ink and 8 points at each side (Cursor's `4px 8px`), a dot before them only
    /// where the thing needs the person, no box at rest, the wash of a hover under the pointer, and the fill of a picked choice while its card is open (`chip_fill`,
    /// `chip_wash`, `chip_ink`). It is no stop of the Tab key: Tab belongs to the field and the terminal. The chip of a side opens no card of the row: its press brings
    /// the side's own card back, where it was (b2677). The chip that is the first of the strip (`first`) is moved in and has its dot and its words further apart where the one row has it stand on its
    /// two axes (`foot_row::lead`), and its dot and its words are named, so that where they stand can be read.
    fn count_chip(&self, chip: &Chip, open: bool, first: Option<foot_row::Lead>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let kind = chip.kind;
        let (is_first, lead) = (first.is_some(), first.unwrap_or(foot_row::Lead::NONE));
        let dot = chip.dot.map(|dot| div().flex_none().child(widgets::dot(dot_ink(dot, theme), foot_row::DOT)));
        let dot = dot.map(|dot| if is_first { named(dot, || "chat-foot-first-mark".to_string()) } else { dot });
        let words = SharedString::from(chip.text.clone());
        let words = if is_first { named(div().flex_none().child(words), || "chat-foot-first-words".to_string()).into_any_element() } else { words.into_any_element() };
        let rest_ink = chip_ink(theme, open);
        #[cfg(test)]
        CHIPS.with(|chips| chips.borrow_mut().insert(kind.probe().to_string(), (rest_ink, chip_ink(theme, true), chip_fill(&theme, open))));
        let chip = div()
            .id(("chat-foot-chip", kind as usize))
            .relative()
            .flex_none()
            .h(px(PILL))
            .ml(px(lead.before))
            .px(px(foot_row::SIDE))
            .flex()
            .items_center()
            .gap(px(lead.gap))
            .rounded(px(design::R_SMALL));
        let chip = lit_chip(chip, theme, open)
            .cursor_pointer()
            .text_size(px(foot_row::LABEL))
            .text_color(rest_ink)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| match kind {
                Kind::Side => {
                    this.foot_close(cx);
                    this.ask_on_the_side(window, cx);
                }
                _ => this.foot_toggle(Slot::Chip(kind), cx),
            }))
            .children(dot)
            .child(words);
        named(chip, move || kind.probe().to_string()).into_any_element()
    }

    /// The chip that holds what did not fit (`+2`): it opens the card that lists it.
    fn more_chip(&self, more: foot_row::More, open: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let dot = more.dot.map(|dot| div().flex_none().child(widgets::dot(dot_ink(dot, theme), 7.0)));
        let chip = div()
            .id("chat-foot-chip-more")
            .relative()
            .flex_none()
            .h(px(PILL))
            .px(px(foot_row::SIDE))
            .flex()
            .items_center()
            .gap(px(S2))
            .rounded(px(design::R_SMALL));
        let chip = lit_chip(chip, theme, open)
            .cursor_pointer()
            .text_size(px(foot_row::LABEL))
            .text_color(chip_ink(theme, open))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.foot_toggle(Slot::More, cx)))
            .children(dot)
            .child(SharedString::from(more.text()));
        named(chip, || "chat-foot-chip-more".to_string()).into_any_element()
    }

    /// The card of `+N`: one row for each chip that was folded, which is that chip as it would have stood in the row (a press on it does what it does there).
    fn more_card(&self, row: &Row, acts: &mut Acts, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let rows: Vec<AnyElement> = row.folded.iter().map(|chip| self.chip_element(chip, false, None, acts, cx)).collect();
        div()
            .w_full()
            .min_w_0()
            .p(px(S2))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(S1))
            .rounded(px(design::R_PANEL))
            .bg(field_ground(theme))
            .edged(design::edge_on(&theme, field_ground(theme)))
            .children(rows)
            .into_any_element()
    }

    /// What a body that has no card of its own is given: the ground of the field, the corner of a panel and its edge.
    pub(super) fn chrome(&self, body: AnyElement) -> AnyElement {
        let theme = self.theme;
        div()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .rounded(px(design::R_PANEL))
            .bg(field_ground(theme))
            .edged(design::edge_on(&theme, field_ground(theme)))
            .child(body)
            .into_any_element()
    }

    /// The place of a card: over the row, as wide as it, with the bodies one under the other. It floats over the Thread and takes no room from it; where it
    /// is taller than the Thread has room for (`list` is how tall the Thread was drawn) it scrolls in itself. A press away from it (that is not on the row,
    /// whose chips take their own) shuts it, after the press has done what it was for: a press on an item of a list that a card opened is away from the card
    /// too. A press on it is its own (`occlude`): a part of it that holds no control is no way through to what lies under it.
    fn card_shell(&self, parts: Vec<AnyElement>, list: f32, cx: &mut Context<Self>) -> AnyElement {
        let most = (list - S4).clamp(CARD_LEAST, CARD_MOST);
        named(div().id("chat-foot-card"), || "chat-foot-card".to_string())
            .absolute()
            .left(px(0.0))
            .right(px(0.0))
            .bottom(relative(1.0))
            .mb(px(S1))
            .max_h(px(most))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(S1))
            .occlude()
            .on_mouse_up_out(MouseButton::Left, self.shut_by_a_press_away(cx))
            .children(parts)
            .into_any_element()
    }

    /// The card of the agents as the open state of its tab (`Agents N`, the design's one box): it stands ON the strip with no gap, as wide as the strip, with the
    /// field's own fill, round at its top (`R_PANEL`) and square where it meets the strip, and the line of the strip (one point) along its top and its two sides, so
    /// that card, strip and field are ONE block of one tone. The line is an overlay and keeps one point at the top of the box for itself, as the strip does for its own
    /// (`line`), so a card of 72 points of rows and head is 73 high and the stack from its top to the field's foot is the design's 145. It stands on a box that does not
    /// scroll: where the card is taller than the Thread has room for (`card_shell`'s most height) the rows scroll inside it and the line stays. What stands in it (the head,
    /// the rows) has no frame of its own (`family_bar`).
    fn boxed_card(&self, parts: Vec<AnyElement>, list: f32, fill: gpui_kit::Hsla, edge: gpui_kit::Hsla, cx: &mut Context<Self>) -> AnyElement {
        let most = (list - S4).clamp(CARD_LEAST, CARD_MOST);
        let ring = div().absolute().top_0().left_0().size_full().rounded_t(px(design::R_PANEL)).border_t_1().border_l_1().border_r_1().border_color(edge);
        named(div().id("chat-foot-card"), || "chat-foot-card".to_string())
            .absolute()
            .left(px(0.0))
            .right(px(0.0))
            .bottom(relative(1.0))
            .flex()
            .flex_col()
            .pt(px(1.0))
            .rounded_t(px(design::R_PANEL))
            .bg(fill)
            .on_mouse_up_out(MouseButton::Left, self.shut_by_a_press_away(cx))
            .child(div().id("chat-foot-card-rows").max_h(px(most)).overflow_y_scroll().flex().flex_col().gap(px(S1)).children(parts))
            .child(ring)
            .into_any_element()
    }

    /// What a press away from an open card does: it shuts it, after the press has done what it was for, unless the press was on the strip, whose chips take their own.
    fn shut_by_a_press_away(&self, cx: &mut Context<Self>) -> impl Fn(&gpui_kit::MouseUpEvent, &mut Window, &mut App) + 'static {
        let at = self.pills.foot.row_at.clone();
        let view = cx.entity().downgrade();
        move |event: &gpui_kit::MouseUpEvent, _: &mut Window, cx: &mut App| {
            if at.get().is_some_and(|row| row.contains(&event.position)) {
                return;
            }
            let view = view.clone();
            cx.defer(move |cx| {
                view.update(cx, |this, cx| {
                    this.foot_close(cx);
                })
                .ok();
            });
        }
    }
}
