//! The door from a plan to the work. Under a plan that was decided (the line of a plan that a person approved or left as it is) and under the card of a plan
//! that its turn left, a Thread has two quiet buttons: `Copy plan` and `Implement in a new Thread`. The second opens a new Thread of the same agent in the same
//! folder with the plan in its field, and never sends it: the person reads it, changes it if they want, and sends it. The Thread that held the plan keeps its
//! rows and says nothing of it.
//!
//! This file holds the words of a plan and the rule of when the door is there (pure: `plan_text`, `card_at`, `door`), the two buttons, and what a press asks of
//! the window (`ChatEvent::ImplementPlan`). The new Thread is opened by the window (`Workspace::implement_plan_in_new_thread`).

use super::*;
use crate::chat::ChatLog;
use gpui_kit::component::Disableable as _;
use super::undo::{quiet, quiet_of};

/// Where else a plan goes from its door: the arrow of agents and `Save to file…` (b2078).
pub(super) mod leaves;

/// What the field of the new Thread starts with, over the plan: one line that says what the plan is for, so that the plan, sent as it stands, asks for
/// something (a list of steps alone would be a message with no request in it).
pub(crate) const LEAD: &str = tr_const!("Implement this plan:");

/// What a plan card is at, as far as the door is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Card {
    /// The agent asks to approve it and nothing was answered: the card over the field is the place of the question, and the row says nothing.
    Asking,
    /// It was answered, approved or left as it is (a turn that ended with no answer to the question leaves the plan as it is).
    Decided,
    /// A list of steps that the turn that goes on is telling: it changes under the eyes, and nothing is decided about it.
    AtWork,
    /// A list of steps that its turn left as they were, and how many of them were not done.
    Left { undone: usize },
    /// Not the one that has the buttons: a later card of steps took them, or the agent asked to approve a plan again in the same turn.
    Older,
}

/// Which buttons the card of a plan has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Door {
    /// Neither: nothing is drawn under the card.
    Shut,
    /// `Copy plan` is there, and `Implement in a new Thread` is drawn dim and does nothing.
    Copy,
    /// Both.
    Both,
}

/// The door of a card, by what the card is at and whether the Thread is busy (an agent at work, or a question that waits): a second agent on the folder that
/// the first is working in is not offered, and its button waits until the first has ended.
pub(crate) fn door(card: Card, busy: bool) -> Door {
    match card {
        Card::Asking | Card::AtWork | Card::Older | Card::Left { undone: 0 } => Door::Shut,
        Card::Decided | Card::Left { .. } if busy => Door::Copy,
        Card::Decided | Card::Left { .. } => Door::Both,
    }
}

/// Whether some of `text` can be read by a person: the characters that turn a line round (`wire::is_turning`) are taken out of a plan, and what is
/// left of a plan that was nothing but them is nothing.
fn has_words(text: &str) -> bool {
    text.chars().any(|c| !c.is_whitespace() && !crate::wire::is_turning(c))
}

/// Whether the ask is the approval of a plan, which the agent told whole (`Shape::plan`).
pub(crate) fn asks_a_plan(ask: &Ask) -> bool {
    ask.shape.plan.as_deref().is_some_and(has_words)
}

/// Whether the list of steps has a step with words in it.
fn tells_steps(steps: &[Step]) -> bool {
    steps.iter().any(|step| has_words(&step.what))
}

/// The fence that a line opens or closes: its mark and how many of them stand in a row, where the line begins with three or more.
fn fence_of(line: &str) -> Option<(char, usize)> {
    let line = line.trim_start();
    let mark = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let run = line.chars().take_while(|c| *c == mark).count();
    (run >= 3).then_some((mark, run))
}

/// One step as the item `n` of a numbered list: its first line after the number, and every line that goes on under the words of the first (a blank
/// line stays blank). A fence that the step opens and does not close is closed at its end, so that the steps after it stay steps of the list and are
/// not read as code.
fn numbered(n: usize, words: &str) -> String {
    let mark = format!("{n}. ");
    let under = " ".repeat(mark.len());
    let mut lines: Vec<String> = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    for (at, line) in words.lines().enumerate() {
        fence = match (fence, fence_of(line)) {
            (None, opens) => opens,
            (Some((open, run)), Some((same, count))) if same == open && count >= run && line.trim().chars().all(|c| c == open) => None,
            (held, _) => held,
        };
        lines.push(match (at, line.trim().is_empty()) {
            (0, _) => format!("{mark}{line}"),
            (_, true) => String::new(),
            (_, false) => format!("{under}{line}"),
        });
    }
    if let Some((open, run)) = fence {
        lines.push(format!("{under}{}", open.to_string().repeat(run)));
    }
    lines.join("\n")
}

/// The plan of a list of steps as markdown: the steps numbered from one, as the agent worded them, the ones that are done as well (the words are the plan,
/// and a mark of where it stands would be words that the agent did not say). A step with no words is left out and the numbers do not skip. None where no
/// step has words.
pub(crate) fn plan_text(steps: &[Step]) -> Option<String> {
    let mut items: Vec<String> = Vec::new();
    for step in steps {
        let words = crate::wire::without_turning(&step.what);
        let words = words.trim();
        if has_words(words) {
            items.push(numbered(items.len() + 1, words));
        }
    }
    (!items.is_empty()).then(|| items.join("\n"))
}

/// The plan that an agent asked to approve, as it wrote it: its own blank lines and the spaces that make a line break stay, and the blank lines at its
/// ends do not. None where the ask has none, or one of no words.
pub(crate) fn asked_plan_text(ask: &Ask) -> Option<String> {
    let plan = crate::wire::without_turning(ask.shape.plan.as_deref()?);
    let lines: Vec<&str> = plan.lines().collect();
    let first = lines.iter().position(|line| !line.trim().is_empty())?;
    let last = lines.iter().rposition(|line| !line.trim().is_empty())?;
    Some(lines[first..=last].join("\n").trim_end().to_string())
}

/// The words of a plan row: the steps of a card, or the plan of an ask. None for a row that is neither.
pub(crate) fn text_of(item: &Item) -> Option<String> {
    match item {
        Item::Plan(steps) => plan_text(steps),
        Item::Ask(ask) => asked_plan_text(ask),
        _ => None,
    }
}

/// What the field of a new Thread holds: the lead, a blank line and the plan whole.
pub(crate) fn draft(plan: &str) -> String {
    format!("{}\n\n{plan}", tr!(LEAD))
}

/// Whether the item ends the turn that holds what stands before it: the message of a person that begins the next one, or the footer of this one.
fn ends_a_turn(item: &Item) -> bool {
    matches!(item, Item::User { queued: false, .. } | Item::Footer { .. })
}

/// What the plan row `at` is at, when it is the row of a plan. A card of steps has its buttons only while it is the newest card of the Thread: the lists of
/// to-dos that turn after turn of a long Thread tells would otherwise leave a pair of buttons under each. A plan that was asked to be approved is a decision
/// of its turn: it has its buttons unless the agent asked again in the same turn (a refused plan, and the new one that comes after it), so the plan of an earlier
/// turn keeps its own, and the card of steps that came after an approved plan does not take its buttons away.
pub(crate) fn card_at(log: &ChatLog, at: usize) -> Option<Card> {
    match log.items.get(at)? {
        Item::Plan(steps) if tells_steps(steps) => {
            let newest = log.items.iter().rposition(|item| matches!(item, Item::Plan(steps) if tells_steps(steps)));
            if newest != Some(at) {
                return Some(Card::Older);
            }
            // The plan of the turn that goes on is at work while that turn goes on: with nothing at work it is the plan that the turn left.
            if log.working.is_some() && log.plan_at_work() == Some(at) {
                return Some(Card::AtWork);
            }
            Some(Card::Left { undone: steps.iter().filter(|step| step.status != StepStatus::Done && has_words(&step.what)).count() })
        }
        Item::Ask(ask) if asks_a_plan(ask) => {
            let asked_again = log.items[at + 1..].iter().take_while(|item| !ends_a_turn(item)).any(|item| matches!(item, Item::Ask(later) if asks_a_plan(later)));
            Some(match (asked_again, ask.answer.is_some()) {
                (true, _) => Card::Older,
                (false, false) => Card::Asking,
                (false, true) => Card::Decided,
            })
        }
        _ => None,
    }
}

/// The door of the plan row `at`: shut where the row is no plan.
pub(crate) fn door_at(log: &ChatLog, at: usize) -> Door {
    card_at(log, at).map_or(Door::Shut, |card| door(card, log.working.is_some() || log.asked().is_some()))
}

impl ChatView {
    /// `Copy plan`: the plan of the row `ix` goes to the clipboard as the agent wrote it, and the button says `Copied` for a moment.
    pub(super) fn copy_plan(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(text) = self.terminal.read(cx).chat().and_then(|log| log.items.get(ix)).and_then(text_of) else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = Some((ix, widgets::now()));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED).await;
            this.update(cx, |this, cx| {
                if this.copied.is_some_and(|(_, since)| widgets::now().saturating_duration_since(since) >= COPIED) {
                    this.copied = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// `Implement in a new Thread`: the window opens a new Thread of this agent with the plan of the row `ix` in its field. Nothing is said to the agent and
    /// nothing is added to this Thread. The button is dim while the agent works or asks, and a press that comes anyway (a key, a race) is refused here too.
    pub(super) fn implement_plan(&mut self, ix: usize, cx: &mut Context<Self>) {
        let plan = self.terminal.read(cx).chat().filter(|log| door_at(log, ix) == Door::Both).and_then(|log| log.items.get(ix)).and_then(text_of);
        if let Some(plan) = plan {
            cx.emit(ChatEvent::ImplementPlan(draft(&plan)));
        }
    }

    /// `Implement in a new Thread` from the card that asks (b2058, the list beside `Implement`): the same new Thread as the door's, opened while the plan still waits to be
    /// approved here. Nothing is said to the agent and the question stays as it is: it is answered, or let go, when the person comes back to it.
    pub(super) fn implement_asked_plan(&mut self, ix: usize, cx: &mut Context<Self>) {
        let plan = self.terminal.read(cx).chat().and_then(|log| log.items.get(ix)).filter(|item| matches!(item, Item::Ask(ask) if ask.answer.is_none())).and_then(text_of);
        if let Some(plan) = plan {
            cx.emit(ChatEvent::ImplementPlan(draft(&plan)));
        }
    }

    /// Whether a plan waits to be approved in the field: the card that asks is up (not put away to its pill) and what it asks is the approval of a plan (`ask_card::plan_ready`).
    /// Return on an empty field implements it, and the field says so; words in the field are never this, they tell the agent what to change.
    pub(super) fn plan_waits_in_field(&self, cx: &App) -> bool {
        let Some((ask, ix)) = self.ask_now(cx) else { return false };
        !self.ask.draft.shut && !self.ask.draft.sent && self.ask_spec(&ask, ix, cx).plan_at.is_some()
    }
}

/// The buttons under the plan row `ix`, in a row of their own, or none where the door is shut: `Copy plan`, `Save to file…` (where the Thread works in a folder of this
/// computer), `Implement in a new Thread` and, where the window gave the Thread a list of agents, the arrow beside it that lists them (`leaves::with_menu`); and under the row,
/// while it is open, the card of `Save to file…`. A script knows them as `chat-plan-door-KEY` (the row), `chat-plan-copy-KEY`, `chat-plan-save-KEY`,
/// `chat-plan-implement-KEY` and `chat-plan-implement-more-KEY`, KEY being `ask-N` for the plan of the ask N and the number of the row for a card of steps.
/// `inset` is how far the WORDS of the first button stand from the left of what the row stands under, so that they begin where the words above them do: the row is let out by the padding of a button
/// (`quiet`: `S2`) and so stands at `inset - S2`, to the left of it where the words are on its edge (0), and what only the pointer lights is outside the words.
pub(super) fn under(key: String, ix: usize, inset: f32, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> Option<AnyElement> {
    let (door, copied, saved, folder, agents, card) = view
        .read_with(cx, |this, cx| {
            let door = this.terminal.read(cx).chat().map_or(Door::Shut, |log| door_at(log, ix));
            let copied = this.copied.is_some_and(|(at, since)| at == ix && widgets::now().saturating_duration_since(since) < COPIED);
            let saved = this.leaves.saved.is_some_and(|(at, since)| at == ix && widgets::now().saturating_duration_since(since) < COPIED);
            let folder = this.plan_folder(cx);
            let agents = this.agents_source().and_then(|source| source(cx)).filter(|list| !list.rows.is_empty());
            let card = this.leaves.drawer.as_ref().filter(|drawer| drawer.ix == ix).map(|drawer| (drawer.field.clone(), drawer.said.clone()));
            (door, copied, saved, folder, agents, card)
        })
        .ok()?;
    if door == Door::Shut {
        return None;
    }
    let (copy, implement, save) = (view.clone(), view.clone(), view.clone());
    let copy_key = key.clone();
    let copy_button = named(
        quiet_of(("plan-copy", ix), &[tr!("Copy plan"), tr!("Copied")], usize::from(copied), dim(theme)).on_click(move |_: &ClickEvent, _, cx| {
            copy.update(cx, |this, cx| this.copy_plan(ix, cx)).ok();
        }),
        move || format!("chat-plan-copy-{copy_key}"),
    );
    // It writes a file and tells nobody, so it is there while the agent works too; it is not there where the Thread has no folder on this computer to write in.
    let save_key = key.clone();
    let save_button = folder.as_ref().map(|_| {
        named(
            quiet_of(("plan-save", ix), &[tr!("Save to file\u{2026}"), tr!("Saved")], usize::from(saved), dim(theme)).on_click(move |_: &ClickEvent, window, cx| {
                save.update(cx, |this, cx| this.save_plan_open(ix, window, cx)).ok();
            }),
            move || format!("chat-plan-save-{save_key}"),
        )
    });
    let implement_key = key.clone();
    let mut implement_open = quiet(("plan-implement", ix), tr!("Implement in a new Thread"), dim(theme)).disabled(door == Door::Copy).on_click(move |_: &ClickEvent, _, cx| {
        implement.update(cx, |this, cx| this.implement_plan(ix, cx)).ok();
    });
    // While the agent works the button is dim and does nothing: the tip says why.
    if door == Door::Copy {
        implement_open.interactivity().tooltip(widgets::tip(tr!("Waits until the agent is done"), None, None, theme));
    }
    let implement_button = named(implement_open, move || format!("chat-plan-implement-{implement_key}"));
    // The arrow beside it: the same plan to another agent. It is dim with the button, and stands in the same place as the button's own row, so that the two wrap together.
    let more_key = key.clone();
    let arrow = agents.map(|list| {
        let menu = leaves::with_menu(list, key.clone(), ix, theme, view);
        let button = super::cards::icon_button(("plan-implement-more", ix), assets::CHEVRON_DOWN, theme, cx).disabled(door == Door::Copy);
        named(
            div().flex_none().child(widgets::list_button(("plan-implement-more-list", ix), button, Anchor::BottomRight, menu, widgets::tip(tr!("Implement with another agent"), None, None, theme))),
            move || format!("chat-plan-implement-more-{more_key}"),
        )
    });
    let row = named(
        div()
            .id(("plan-door", ix))
            .w_auto()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(S1))
            .ml(px(inset - S2))
            .child(copy_button)
            .children(save_button)
            .child(div().flex_none().flex().items_center().child(implement_button).children(arrow)),
        {
            let key = key.clone();
            move || format!("chat-plan-door-{key}")
        },
    );
    let folder_words = folder.map(|folder| folder.to_string_lossy().into_owned()).unwrap_or_default();
    let card = card.map(|(field, said)| leaves::drawer(&key, ix, &folder_words, &field, said.as_ref(), theme, view));
    Some(div().id(("plan-leaves", ix)).w_full().flex().flex_col().gap(px(S1)).child(row).children(card).into_any_element())
}
