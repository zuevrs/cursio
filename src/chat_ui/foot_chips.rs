//! The row over the field, drawn (build125, `foot_stack_calm`; the rule of the row is `foot_row.rs`). What stood over the card as strips and pills, one
//! above the other, is ONE row of chips at the card's own edge: `Plan 3/7`, `Agents 2`, `Queue 2`, `Files 3`, then the three that say how the folder stands
//! (the changes, the branch, the server). A press on a chip of the first four opens its card over it, which holds what its strip held (the plan, the
//! roster of the agents and the panes the Thread started, the queued lines, the offered files); the other three keep the action that their pill had, and the
//! last chip, where there is one, is the word of what the Thread has off (`Undo off`, b770: it is said here once and nothing stands under the field), whose press opens
//! a small card that says why and what to do. One card
//! is open at a time, a press away from it or Escape shuts it, and it stands over the row and over the Thread without taking any room from either.
//!
//! The working line (`edge`) stands at the left end of the row while the row has chips, and on the card's top edge, half over it, as it always did, when it
//! has none. A row with no chip has no height at all. The Thread asks something (`ask_dock`): the row is not drawn then.
//!
//! The row has no motion of its own: it takes its height from the box of the list in the frame in which its first chip comes and gives it back in the frame in
//! which its last goes, as a strip did, and the Thread above gives way by the rule of the live line (`rest.rs`, `Room::give_up`): a pane with room does not move,
//! a pane without room rises by the row's height in a glide of `Tempo::LEAVE`, and none moves where motion is not wanted. (A growth of its own made two moves of
//! it, the row's and then the rows', and left a box of the old height under a card that came in its place: the card was drawn 20 points off where a script had
//! just read it.)

use super::cursor::Acts;
use super::foot_row::{self, Chip, Dot, Facts, Hold, Kind, PlanFacts, Row, Slot};
use super::*;
use std::cell::Cell;
use std::rc::Rc;

/// What stands between the row and the card of the field: the row keeps this much air over it, as the pills did.
const AIR: f32 = S2;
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

/// What the row gives back to the composer.
pub(super) struct Foot {
    /// The row with its chips, and the card that is open over it: none where there is no chip (and no height).
    pub row: Option<AnyElement>,
    /// The working line, when the row did not take it: it stands on the card's top edge then.
    pub pill: Option<AnyElement>,
}

/// The colour of a dot on a chip: the tokens for dots, as the branch chip has them.
fn dot_ink(dot: Dot, theme: Theme) -> gpui_kit::Hsla {
    match dot {
        Dot::Waiting => theme.waiting,
        Dot::Done => theme.done,
        Dot::Danger => theme.danger,
        Dot::Quiet => theme.text_faint,
    }
}

impl ChatView {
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

    /// The row of chips over the field for this frame, and what it makes of the working line. `asking` is whether the Thread asks the person something in a
    /// card of its own (nothing else stands over the field then), `working` whether the agent is at work, `field_is_there` whether there is a field to add
    /// to (a Thread that ended has a band in its place), `pill` the working line.
    pub(super) fn foot(&mut self, asking: bool, working: bool, field_is_there: bool, pill: Option<AnyElement>, window: &mut Window, cx: &mut Context<Self>) -> Foot {
        // What is not drawn is not named: a script draws frame after frame and never clears what it knows, so the card that was shut, and the chips that stood
        // in the card of `+N` or are folded behind it, are named again only by the frame that draws them.
        forget_named("chat-foot-chip-");
        forget_named("chat-foot-card");
        // What the pills say, and what the plan says, in this order: each says which card of the Thread it stands for (`spans.watch`), and the first to
        // say it is the one that is asked.
        let mut acts = self.pills_above(working, cx);
        let plan = self.plan_strip(self.pills.foot.hold.is_open(Kind::Plan) && !asking, cx);
        let family = self.family_counts(cx);
        let running = self.subagents_running(cx) + family.running;
        let queued = self.queued_lines(cx).0.len();
        let files_up = self.pills.foot.hold.is_open(Kind::Files) && !asking;
        let (files, error) = self.offered(field_is_there, files_up, window, cx);
        let undo = self.terminal.read(cx).chat().and_then(|log| log.quiet_of(chat::QuietKey::Undo).cloned());
        let facts = Facts {
            plan: plan.facts,
            goal: plan.goal,
            agents: foot_row::AgentsFacts { running, asks: !family.asking.is_empty(), refused: family.refused, listed: self.subagents_listed(cx) || family.open > 0 },
            queued,
            files: files.len(),
            error: error.is_some(),
            changes: acts.changes.as_ref().map(|(words, _)| words.clone()),
            branch: acts.branch.as_ref().map(|(words, dot, _)| (words.clone(), *dot)),
            ports: acts.ports.as_ref().map(|(words, _)| words.clone()),
            undo: undo.as_ref().map(|quiet| quiet.word.clone()),
            asking,
        };
        // The room is the card's: the pane without the sides of the composer, and no wider than the column.
        let (pane, list) = self.rail.read(cx).room().unwrap_or((COLUMN, 480.0));
        let room = pane.min(COLUMN) - 2.0 * S4;
        let row = foot_row::plan(&facts, room, pill.is_some().then_some(foot_row::PILL_LEAST));
        self.pills.foot.hold.keep(&row);
        // The list of what can be named stands over the field, where the card would: the card is shut, and the row is held back (not drawn, with its room
        // kept, so that the field does not move) for as long as the list is up. What is being typed is what is looked at.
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
        if row.is_empty() {
            forget_named("chat-foot-");
            acts.forget_unplaced();
            return Foot { row: None, pill };
        }
        let chips: Vec<AnyElement> = row.chips.iter().map(|chip| self.chip_element(chip, open == Some(Slot::Chip(chip.kind)), &mut acts, cx)).collect();
        let more = row.more.map(|more| self.more_chip(more, open == Some(Slot::More), cx));
        let body: Option<Vec<AnyElement>> = match open {
            Some(Slot::Chip(Kind::Plan)) => plan.card.map(|card| vec![card]),
            Some(Slot::Chip(Kind::Agents)) => {
                let parts: Vec<AnyElement> = self.subagents_roster(cx).into_iter().chain(self.family_bar(window, cx)).collect();
                (!parts.is_empty()).then_some(parts)
            }
            Some(Slot::Chip(Kind::Queue)) => self.queued_strip(cx).map(|strip| vec![self.chrome(strip)]),
            Some(Slot::Chip(Kind::Files)) => self.suggestions_card(files, error, cx).map(|card| vec![card]),
            Some(Slot::More) => Some(vec![self.more_card(&row, &mut acts, cx)]),
            // What the Thread has off says why in its card, in a column that reads (`view_strips::quiet_body`), the parts of it named `chat-foot-card-undo-*`.
            Some(Slot::Chip(Kind::Undo)) => undo.map(|quiet| {
                let words = super::view_strips::quiet_body(&quiet, "chat-foot-card-undo", self.theme, None);
                vec![self.chrome(div().w_full().p(px(S3)).child(words).into_any_element())]
            }),
            // The three that say how the folder stands have no card of their own: their press is what their pill did.
            Some(Slot::Chip(_)) | None => None,
        };
        // A piece that the row did not take, and the card of `+N` did not either, was not drawn: the names inside it are not to be believed (b708).
        acts.forget_unplaced();
        let card = body.map(|parts| self.card_shell(parts, list, cx));
        let at = self.pills.foot.row_at.clone();
        let height = if pill.is_some() { CHIP } else { PILL };
        let row_el = div()
            .id("chat-foot-row")
            .relative()
            .w_full()
            .min_w_0()
            .h(px(height))
            .mb(px(AIR))
            .flex()
            .items_center()
            .gap(px(foot_row::GAP))
            .when(held_back, |row| row.invisible())
            // Where the row is, so that a press on it is not taken for one away from the card.
            .child(gpui_kit::canvas(move |bounds, _, _| at.set(Some(bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
            // The working line gives way before a chip is folded, down to what it can still say.
            .children(pill.map(|pill| div().flex().min_w(px(foot_row::PILL_LEAST)).child(pill)))
            .children(chips)
            .children(more)
            .children(card);
        let row_el = named(row_el, || "chat-foot-row".to_string());
        // A hidden box is measured all the same, so the probe is told that it is drawn at nothing: that is how a test and a script see that it is not
        // there to be pressed.
        let row_el = crate::probe::with_opacity(if held_back { 0.0 } else { 1.0 }, (0.0, 0.0), row_el);
        Foot { row: Some(row_el), pill: None }
    }

    /// One chip of the row: a count that opens its card (`Plan 3/7`, `Agents 2`, `Queue 2`, `Files 3`), or the pill that says how the folder stands, which
    /// keeps its own press and its own names inside a box that is the chip's name.
    fn chip_element(&self, chip: &Chip, open: bool, acts: &mut Acts, cx: &mut Context<Self>) -> AnyElement {
        let piece = |taken: Option<AnyElement>| div().flex_none().children(taken);
        let kind = chip.kind;
        match kind {
            Kind::Plan | Kind::Agents | Kind::Queue | Kind::Files | Kind::Undo => self.count_chip(chip, open, cx),
            Kind::Changes => named(piece(acts.changes.take().map(|(_, element)| element)), move || kind.probe().to_string()).into_any_element(),
            Kind::Branch => named(piece(acts.branch.take().map(|(_, _, element)| element)), move || kind.probe().to_string()).into_any_element(),
            Kind::Ports => named(piece(acts.ports.take().map(|(_, element)| element)), move || kind.probe().to_string()).into_any_element(),
        }
    }

    /// A chip that opens a card: a rectangle of the ladder 24 high with its words in the ink of the text, a dot before them only where the thing needs the
    /// person, and the fill of a pressed choice while its card is open. It is no stop of the Tab key: Tab belongs to the field and the terminal.
    fn count_chip(&self, chip: &Chip, open: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let kind = chip.kind;
        let dot = chip.dot.map(|dot| div().flex_none().child(widgets::dot(dot_ink(dot, theme), 7.0)));
        let chip = div()
            .id(("chat-foot-chip", kind as usize))
            .relative()
            .flex_none()
            .h(px(PILL))
            .px(px(S3))
            .flex()
            .items_center()
            .gap(px(S2))
            .rounded(px(design::R_SMALL))
            .bg(if open { design::selected(&theme, Tone::Raised) } else { design::hover(&theme, Tone::Raised) })
            .hover(move |style| style.bg(design::selected(&theme, Tone::Raised)))
            .pressed_tone(&theme, Tone::Raised)
            .cursor_pointer()
            .text_size(px(META))
            .text_color(theme.text)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.foot_toggle(Slot::Chip(kind), cx)))
            .children(dot)
            .child(SharedString::from(chip.text.clone()));
        // The word of what is off says why when it is rested on, as it did in the strip; its card says it again with what a person can do.
        let chip = match (kind, self.terminal.read(cx).chat().and_then(|log| log.quiet_of(chat::QuietKey::Undo))) {
            (Kind::Undo, Some(quiet)) => chip.tooltip(widgets::tip_with(quiet.word.clone(), quiet.reason.clone(), theme)),
            _ => chip,
        };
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
            .px(px(S3))
            .flex()
            .items_center()
            .gap(px(S2))
            .rounded(px(design::R_SMALL))
            .bg(if open { design::selected(&theme, Tone::Raised) } else { design::hover(&theme, Tone::Raised) })
            .hover(move |style| style.bg(design::selected(&theme, Tone::Raised)))
            .pressed_tone(&theme, Tone::Raised)
            .cursor_pointer()
            .text_size(px(META))
            .text_color(theme.text)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.foot_toggle(Slot::More, cx)))
            .children(dot)
            .child(SharedString::from(more.text()));
        named(chip, || "chat-foot-chip-more".to_string()).into_any_element()
    }

    /// The card of `+N`: one row for each chip that was folded, which is that chip as it would have stood in the row (a press on it does what it does there).
    fn more_card(&self, row: &Row, acts: &mut Acts, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let rows: Vec<AnyElement> = row.folded.iter().map(|chip| self.chip_element(chip, false, acts, cx)).collect();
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
    fn chrome(&self, body: AnyElement) -> AnyElement {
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
    /// too.
    fn card_shell(&self, parts: Vec<AnyElement>, list: f32, cx: &mut Context<Self>) -> AnyElement {
        let at = self.pills.foot.row_at.clone();
        let view = cx.entity().downgrade();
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
            .on_mouse_up_out(MouseButton::Left, move |event: &gpui_kit::MouseUpEvent, _, cx| {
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
            })
            .children(parts)
            .into_any_element()
    }
}
