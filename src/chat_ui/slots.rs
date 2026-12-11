//! Where the controls at the foot of the card stand, and what is left out when they do not all fit.
//!
//! THE RULE of what is in the bar (`build16_form_calm`, from the owner's word of 2026-10-23 that the form of a Thread carries too much at
//! once and Cursor's less): at rest the bar shows what the user DOES (add, choose the model, speak, send), and what the agent is set to
//! only when it is not the usual. So at rest it has the `+` and the model at the left and the voice and the send at the right, and nothing else. The mode,
//! every other option, how full the context is, how much of the plan is left, the door to an agent's own settings sheet and the buttons
//! of plugins are rows of the model's menu below its second hairline (`model_menu`, `calm`), one step away, with the names they had. The
//! bar mirrors a thing only while it matters: the mode and any option while it is not at its usual (a chip each, as small as ever), the
//! words of the plan while it is nearly gone, and the ring of the context from `calm::RING_FROM` per cent full. A bar that has no chip of
//! the model has no menu to hold them and keeps them as they were (`calm::plan`).
//!
//! The controls, then (the owner's A910, way C, build305): the CARD's row, each control 24 high and 4 from the next, the whole row 8 in from the sides and the bottom of the card: the
//! `+` at the left, the model's chip, the voice and the Send (or Stop) at the right, where the eye ends. The model is in the card, in the row of the words, and it says less before the
//! words of the field have less than `field::TEXT_LEAST`: its mark, name and level, then its mark and level, then its mark alone (`Form`, `one_row`, `stacked_forms`); never the stacked
//! card for one line of words. The FOOT LINE under the card is ONE line of 20 with its chips 20 high: the access chip, the chain of where the Thread works, the settings that are not
//! the usual, what the Thread was given (`Slot::Given`: the tools, after the chip of the place it runs at) and the overflow at the left; how much of the plan is left and the ring of the
//! context at the right (`Bar::new` with `foot`). Nothing in either wraps and nothing is made
//! smaller to fit: what does not fit the foot line goes behind the overflow, which opens the same menus as a list, and the order in which its controls are kept is the order in
//! which they are missed least last (`Slot::keeping`).
//!
//! This file has the rule of the room (`plan`, a pure function of how wide each control is and how wide the bar is) and the element that
//! applies it (`Bar`). The widths are the controls' own, measured in the frame they are drawn in, so that none is guessed, and the bar that
//! is drawn is the one that was planned for the room it has in that same frame, not the one before.

use super::*;
use gpui_kit::{AvailableSpace, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels, Style, point, size, transparent_black};
use std::rc::Rc;
use crate::design::Shaped;

mod row;
#[cfg(test)]
mod row_tests;
#[cfg(test)]
mod chip_room_tests;

/// How high every control of the bar is (the card's `field::CONTROLS`, the Send button's too), and the room between one and the next.
pub(super) const HEIGHT: f32 = field::CONTROLS;
pub(super) const GAP: f32 = S1;
/// How big the ring of the context is: its stroke is part of this. The button that holds it keeps the press size of the line it stands in (`field::FOOT_CHIP`), so a ring that is
/// smaller than the chips beside it (the owner's A933f: «иконка контекстного окна кажется большой») moves nothing around it.
pub(super) const RING: f32 = 14.0;
/// How wide the overflow is: round, as high as the bar.
pub(super) const MORE: f32 = HEIGHT;
/// The least that the chip of the model is cut to where the room is short: its disc, the first letters of its name with an ellipsis,
/// and the caret. A bar that cannot give it this much has a second row.
pub(super) const MODEL_LEAST: f32 = 96.0;
/// The least that the chain of where the Thread works is cut to where the room is short: its folder, its picture and a few letters. Under it the chain is not drawn, so
/// it never takes the room of a control that the bar had before it.
pub(super) const WHERE_LEAST: f32 = 72.0;
/// What a width is let go over by, so that a sum of fractions that comes to the width does not tip a control out of its row.
const EPS: f32 = 0.01;
/// How wide the bar of the card is at least for all of its controls to stand in ONE row with the model's chip as its mark alone: the `+`, the model, the voice and the send,
/// each 24 and 4 from the next. Under it (a pane under about 150 points, which gives up) the bar is planned as it always was, with an overflow.
pub(super) const STACK_LEAST: f32 = 4.0 * HEIGHT + 3.0 * GAP;
/// Where the buttons of plugins begin in the order of keeping: after any setting that an agent has (a place is a handful at most).
const PLUGINS_LAST: usize = 64;

/// A control of the bar. They are ordered by [`Slot::bar_order`] from the left, so that the order of the type is the order of
/// the bar; what is kept first when the room is short is another order (`keeping`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Slot {
    /// The `+` that attaches files.
    Attach,
    /// The model, with how much it thinks inside the chip.
    Model,
    /// How much of the plan is left, for an agent that has told (`limits::left_words`): a small quiet chip that is only read. It stands
    /// where there is room for everything else and for it, and it is not listed behind the overflow where there is none (`plan`).
    Left,
    /// How freely the agent acts, for an agent that has modes.
    Mode,
    /// Any other setting, by its place among the agent's others.
    Other(usize),
    /// A button that a plugin put here, by its place among the plugins' (`ChatView::set_plugin_actions`): the end of the left, after the
    /// settings. It stands before the overflow, and not at the end of this list, because the order of the type is the order of the bar.
    Plugin(usize),
    /// The overflow: where the controls that did not fit are, as a list.
    More,
    /// How full the context is.
    Ring,
    /// Dictation.
    Voice,
    /// Send, which is Stop while the agent works.
    Send,
    /// An option that is as it is by default, by its place among the agent's others, for a bar that has no menu of the model to hold it
    /// (`calm::plan`): the bar says nothing of it, so it is never in the bar and always a menu in the list behind the overflow. (At the end
    /// of the list: it does not stand anywhere.)
    Menu(usize),
    /// The text of the field, in the bar that is the one row: it stands after the `+` (at the left edge of the bar where there is none) and has the
    /// room that the `+` and the controls at the right leave it, so it is the one control that has no width of its own, is never planned and never
    /// goes behind the overflow. A stacked bar has none.
    Text,
    /// Where the Thread works, `folder > branch`: the least of the bar's controls. It stands after the `+`, in the room that
    /// every other control leaves and no more, cut from the right (the branch first) and not drawn under `WHERE_LEAST`; it is never behind the overflow and never makes
    /// the overflow needed, as the chip of what is left of the plan. (At the end of the list: the order of the bar is `bar_order`.)
    Where,
    /// Where the work will run in a Thread that has not begun, `This folder` or `New worktree` (`isolation`): it stood in a row over the field, and the owner's A868 took that row
    /// away where the bar has the chain. It stands after the chain, in the room that the chain leaves when its words are whole, and is a menu behind the overflow where there is
    /// none (`plan_with_bare`), so the chain never gives up room for it. (At the end of the list: the order of the bar is `bar_order`.)
    Isolation,
    /// Where the Thread runs, one quiet chip after the chain, `This Mac` or the name of the Computer, whose press opens the list of places (the owner's A959, P1: Cursor's foot has it).
    /// It stands after the chain and the chip of the isolation in the room that they leave when their words are whole, and is not drawn where there is none: it is no menu
    /// behind the overflow, for the head of the pane and the list of the new Thread's row have the way to the places too (`plan_with_bare`). (At the end of the list.)
    Place,
    /// A chip of what the Thread was given, by its place among those chips (`strip::Stands::FootRow`): the Cursio tools, then what was allowed for the session and the words of what is off, in the
    /// order of `strip::strip_items`. It stands after the chip of the place the Thread runs at, in the room that the chain, the isolation and the place leave when their words are whole, and where
    /// there is none it is a row of the overflow's list, as the isolation is (`plan_with_bare`): what the Thread was given is never left unsaid for want of room. (At the end of the list.)
    Given(usize),
}

impl Ord for Slot {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.bar_order().cmp(&other.bar_order())
    }
}

impl PartialOrd for Slot {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Slot {
    /// Where it stands in the bar from left to right.
    fn bar_order(self) -> (u8, usize) {
        match self {
            Slot::Attach => (0, 0),
            Slot::Text => (0, 1),
            Slot::Where => (0, 2),
            Slot::Isolation => (0, 3),
            Slot::Place => (0, 4),
            Slot::Given(place) => (0, 5 + place),
            Slot::Model => (1, 0),
            Slot::Left => (2, 0),
            Slot::Mode => (3, 0),
            Slot::Other(place) => (4, place),
            Slot::Plugin(place) => (5, place),
            Slot::More => (6, 0),
            Slot::Ring => (7, 0),
            Slot::Voice => (8, 0),
            Slot::Send => (9, 0),
            Slot::Menu(place) => (10, place),
        }
    }

    /// Whether it stands at the right of the bar, against the send, and not at the left, after the `+`: the model with its mark and how much it thinks, the ring, the voice
    /// and the send (the owner's A910: the model is in the card's row, at the right of the words, and at the right of the stacked card's bottom row).
    fn right(self) -> bool {
        matches!(self, Slot::Model | Slot::Ring | Slot::Voice | Slot::Send)
    }

    /// Where it stands from left to right in the FOOT row under the card (`Bar::new` with `foot`): how freely the agent acts first, then where the Thread works, then the rest of the
    /// left, and the overflow last of the left; at the right the model, what is left of the plan and the ring (`foot_right`).
    fn foot_order(self) -> (u8, usize) {
        match self {
            Slot::Mode => (0, 0),
            Slot::Where => (1, 0),
            Slot::Isolation => (1, 1),
            Slot::Place => (1, 2),
            Slot::Given(place) => (1, 3 + place),
            Slot::Other(place) => (2, place),
            Slot::Plugin(place) => (3, place),
            Slot::More => (4, 0),
            Slot::Menu(place) => (5, place),
            other => {
                let (group, place) = other.bar_order();
                (6 + group, place)
            }
        }
    }

    /// Whether it stands at the right of the foot line, where the eye ends: the plan that is left and the ring of the context (the model is in the card).
    fn foot_right(self) -> bool {
        matches!(self, Slot::Left | Slot::Ring)
    }

    /// How early it is kept when the room is short, the first being 0: the send, the model with how much it thinks, the `+`, the mode,
    /// the voice, the ring, and then the other settings in their own order (the sandbox, how it asks), and last the buttons of plugins
    /// in their own order, so that a plugin never takes the room of what the bar had before it. What a person reaches for to say
    /// something stays longest; a setting that is read and not changed goes first. The overflow is not kept: it is there when something
    /// is not.
    fn keeping(self) -> usize {
        match self {
            Slot::Send | Slot::More | Slot::Text => 0,
            Slot::Model => 1,
            // Never kept by this order: they have what is over, and no more (see `plan`).
            Slot::Left | Slot::Where => usize::MAX / 4,
            Slot::Attach => 2,
            Slot::Mode => 3,
            Slot::Voice => 4,
            Slot::Ring => 5,
            Slot::Other(place) => 6 + place,
            // Never kept by this order either: they have what is over after the chain (`plan_with_bare`).
            Slot::Isolation | Slot::Place | Slot::Given(_) => usize::MAX / 4,
            // Never in the bar: where it would be kept makes no difference.
            Slot::Menu(place) => usize::MAX / 2 + place,
            Slot::Plugin(place) => PLUGINS_LAST + place,
        }
    }
}

/// How the chip of the model is drawn in the card (the owner's A910): WHOLE (its mark, its name and how much it thinks), the MARK and the LEVEL only, or the MARK alone. The
/// card says less of the model before it gives the words less than `field::TEXT_LEAST`, and it is the chip that says less, never the stacked card for one line of words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Form {
    #[default]
    Whole,
    Level,
    Mark,
    /// The chip of a model whose name is longer than the short chip says it (`Short::full`), where the row has room for more of the name than the short chip has: the words keep
    /// their least and the chip takes the rest, up to the name whole, and the layout cuts what is beyond the room with an ellipsis (`Plan::model`), so a name is cut by the room
    /// that the row has and not by a count of letters.
    Full,
}

/// How wide the two shorter chips of the model are, in points: `level` is none for a model that has no level to say. `full` is how wide its chip is with the name whole, for a model
/// whose name is longer than its whole chip says it (`chat_options::ModelControl::chip_with_room`), and none for every other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Short {
    pub level: Option<f32>,
    pub mark: f32,
    pub full: Option<f32>,
}

/// A control and how wide it is when it is as wide as what it says, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Item {
    pub slot: Slot,
    pub width: f32,
}

/// What stands where.
#[derive(Debug, PartialEq)]
pub(super) struct Plan {
    /// The controls that stand in the bar, a row at a time and each row from the left, the overflow among them where something is left
    /// out. Almost always one row.
    pub rows: Vec<Vec<Slot>>,
    /// What went behind the overflow, in the order of the bar.
    pub behind: Vec<Slot>,
    /// How wide the chip of the model is made, where it is cut because the room is short; none where it is as wide as its words.
    pub model: Option<f32>,
    /// Whether the chip of the model is drawn without the word of how much it thinks: that word is the first thing the chip gives up where
    /// the room is short, and only then is the name cut.
    pub bare: bool,
    /// How wide the chain of where the Thread works is made, where the room that is left is shorter than its words; none where it is as wide as they are, or is not there.
    pub chain: Option<f32>,
}

impl Plan {
    /// Everything that stands in the bar, in the order of the bar.
    #[cfg(test)]
    pub(super) fn shown(&self) -> Vec<Slot> {
        self.rows.concat()
    }
}

/// How many rows the bar has when it is `width` wide: the model, the overflow and the send must make one. This is all that decides it, so
/// that the bar can be asked how high it is before a control of it has been measured.
pub(super) fn rows(width: f32, model: bool) -> usize {
    if model && width + EPS < MODEL_LEAST + GAP + MORE + GAP + HEIGHT { 2 } else { 1 }
}

/// How high a bar of `rows` rows is.
pub(super) fn height(rows: usize) -> f32 {
    rows.max(1) as f32 * HEIGHT + (rows.max(1) - 1) as f32 * GAP
}

/// What of `items` stands in a bar that is `width` wide, and what goes behind the overflow, for a model chip that has no shorter form
/// (`plan_with_bare`).
#[cfg(test)]
pub(super) fn plan(width: f32, items: &[Item]) -> Plan {
    plan_with_bare(width, items, None)
}

/// What of `items` stands in a bar that is `width` wide, and what goes behind the overflow. The send and the model are always there; the
/// rest are kept in the order of `Slot::keeping`, as many as fit, and the others stand in the list of the overflow, whose own room is
/// counted only when it is needed. A control that is kept is kept in a wider bar too. What is only a menu (`Slot::Menu`) is behind the
/// overflow at every width, and the overflow is there for it.
///
/// Where even the send and the model do not fit, the model gives up the word of how much it thinks first (`bare` is how wide its chip is
/// without it: `Plan::bare`), and only if that is not enough is its name cut with an ellipsis to the room that is left, and no less than
/// `MODEL_LEAST`. The word goes after every other control has gone, and not before: a control that was kept is never brought back by it,
/// so a bar that is narrowed only ever loses things.
///
/// The chips that stand after the chain are the last of the controls (`late`): where the work will run, the place it runs at and what the Thread was given. The chain does not give up its
/// room for them, so the others are planned without them, and each stands after the chain, in the order of the bar, where the room that is left holds it whole. Where it does not hold one that
/// has a menu (the isolation, what the Thread was given) it is a row of the overflow's list, which the others are planned with (the overflow takes its room, and the chips before it are asked
/// again for the room that is left: a chip that stood is a row of the list if the dots took its room). The place has no list and is not drawn where there is no room.
pub(super) fn plan_with_bare(width: f32, items: &[Item], bare: Option<f32>) -> Plan {
    let late = |slot: Slot| matches!(slot, Slot::Isolation | Slot::Place | Slot::Given(_));
    let mut after: Vec<Item> = items.iter().filter(|item| late(item.slot)).copied().collect();
    if after.is_empty() {
        return plan_core(width, items, bare);
    }
    after.sort_by_key(|item| item.slot);
    let others: Vec<Item> = items.iter().filter(|item| !late(item.slot)).copied().collect();
    let holds = |plan: &Plan, chip: f32| plan.rows.len() == 1 && plan.model.is_none() && !plan.bare && width - row_width(plan, items, bare) + EPS >= GAP + chip;
    // What is a row of the overflow's list, as the menus that it is planned as: each is as wide as nothing, and a plan that has one has the overflow. They are named again for what they are.
    let mut held_back: Vec<Slot> = Vec::new();
    loop {
        let menus = (0..held_back.len()).map(|number| Item { slot: Slot::Menu(usize::MAX / 4 + number), width: 0.0 });
        let mut planned = others.clone();
        planned.extend(menus);
        let mut plan = plan_core(width, &planned, bare);
        let mut turned_out = None;
        for chip in after.iter().filter(|chip| !held_back.contains(&chip.slot)) {
            if holds(&plan, chip.width) {
                if let Some(row) = plan.rows.first_mut() {
                    row.push(chip.slot);
                    row.sort();
                }
            } else if chip.slot != Slot::Place {
                turned_out = Some(chip.slot);
                break;
            }
        }
        match turned_out {
            Some(slot) => held_back.push(slot),
            None => {
                for (number, slot) in held_back.iter().enumerate() {
                    let menu = Slot::Menu(usize::MAX / 4 + number);
                    for behind in plan.behind.iter_mut().filter(|behind| **behind == menu) {
                        *behind = *slot;
                    }
                }
                plan.behind.sort();
                return plan;
            }
        }
    }
}

/// A plan whose chain is cut, made again for the chain's picture alone (`Entry::compact`, `picture` points wide): a fixed word of the window is whole or not there, never cut in the
/// middle, and the room that the picture does not take goes to the chips after the chain (the place, what the Thread was given) as it does where the chain stands whole. The plan that is
/// drawn, and whether it is the picture's; the plan as it was where the chain is not cut, or the picture would not stand either.
pub(super) fn replanned_with_picture(plan: Plan, width: f32, items: &[Item], bare: Option<f32>, picture: f32) -> (Plan, bool) {
    if plan.chain.is_none() {
        return (plan, false);
    }
    let again: Vec<Item> = items.iter().map(|item| if item.slot == Slot::Where { Item { slot: item.slot, width: picture } } else { *item }).collect();
    let second = plan_with_bare(width, &again, bare);
    if second.chain.is_none() && second.rows.iter().any(|row| row.contains(&Slot::Where)) { (second, true) } else { (plan, false) }
}

/// A plan in which the place the Thread runs at, which had no room for its words and so was not drawn, is made again for its picture alone (`Entry::compact` of the place in
/// `branch_chip::place_entry`, `picture` points wide). A place that is not drawn says nothing of where the Thread runs, and in a language whose words for the other chips are longer
/// (Russian at 900 points with the Files panel open) the line lost it where the English one kept it. The picture stands only where it takes nothing else out of the row: the chain, the
/// model and what is behind the overflow are what the plan had. The plan that is drawn, and whether it is the picture's.
pub(super) fn replanned_with_place_picture(plan: Plan, width: f32, items: &[Item], bare: Option<f32>, picture: f32) -> (Plan, bool) {
    let placed = |plan: &Plan| plan.rows.iter().any(|row| row.contains(&Slot::Place));
    if placed(&plan) || !items.iter().any(|item| item.slot == Slot::Place) {
        return (plan, false);
    }
    let again: Vec<Item> = items.iter().map(|item| if item.slot == Slot::Place { Item { slot: item.slot, width: picture } } else { *item }).collect();
    let second = plan_with_bare(width, &again, bare);
    if placed(&second) && second.behind == plan.behind && second.model == plan.model && second.bare == plan.bare && second.chain == plan.chain { (second, true) } else { (plan, false) }
}

/// How wide the one row of a plan is, the controls as wide as the plan makes them (the model cut or without its word, the chain cut) with the gaps between them.
fn row_width(plan: &Plan, items: &[Item], bare: Option<f32>) -> f32 {
    let wide = |slot: Slot| items.iter().find(|item| item.slot == slot).map_or(0.0, |item| item.width);
    let row = plan.rows.first().map(Vec::as_slice).unwrap_or_default();
    let each = |slot: Slot| match slot {
        Slot::Model => plan.model.or(bare.filter(|_| plan.bare)).unwrap_or_else(|| wide(Slot::Model)),
        Slot::Where => plan.chain.unwrap_or_else(|| wide(Slot::Where)),
        slot => wide(slot),
    };
    row.iter().map(|&slot| each(slot)).sum::<f32>() + GAP * row.len().saturating_sub(1) as f32
}

/// `plan_with_bare` for controls that have no chip of where the work will run.
fn plan_core(width: f32, items: &[Item], bare: Option<f32>) -> Plan {
    let of = |slot: Slot| items.iter().find(|item| item.slot == slot).map(|item| item.width);
    // The send is the card's control: the foot line under it has none, and a line that has none holds neither room nor a gap for one.
    let (send, model, more) = (of(Slot::Send), of(Slot::Model), of(Slot::More).unwrap_or(MORE));
    let bare = model.zip(bare).filter(|&(model, bare)| bare + EPS < model).map(|(_, bare)| bare);
    // The chip of what is left of the plan is not kept in the order of the others, for it has no place among them: it stands where the
    // bar has room for everything else and for it, and is not there where it has not, and neither stands behind the overflow nor makes
    // the overflow needed. So it never takes the room of a control that the bar had before it.
    let left = of(Slot::Left);
    // The chain of where the Thread works is the least of the controls: it stands where there is room for everything else, the chip of the plan that is left included,
    // and it is cut to what is left (not under `WHERE_LEAST`). It neither stands behind the overflow nor makes the overflow needed.
    let place = of(Slot::Where);
    let menus: Vec<Slot> = items.iter().map(|item| item.slot).filter(|slot| matches!(slot, Slot::Menu(_))).collect();
    let mut rest: Vec<Item> = items
        .iter()
        .filter(|item| !matches!(item.slot, Slot::Send | Slot::Model | Slot::More | Slot::Left | Slot::Where | Slot::Menu(_)))
        .copied()
        .collect();
    rest.sort_by_key(|item| item.slot.keeping());
    let in_order = |mut slots: Vec<Slot>| {
        slots.sort();
        slots
    };

    if rows(width, model.is_some()) == 2 {
        // The last resort: the model has the first row to itself and the second is the overflow and the send.
        let mut second = vec![Slot::Send];
        if !rest.is_empty() || !menus.is_empty() {
            second.insert(0, Slot::More);
        }
        let without = bare.is_some_and(|bare| model.is_some_and(|model| model > width + EPS) && bare <= width + EPS);
        let cut = model.filter(|&model| model > width + EPS && !without).map(|_| width.max(0.0));
        let behind = in_order(rest.iter().map(|item| item.slot).chain(menus.iter().copied()).collect());
        return Plan { rows: vec![vec![Slot::Model], second], behind, model: cut, bare: without, chain: None };
    }

    let whole = model.unwrap_or(0.0);
    // How wide the send, the model (as wide as `model_width`) and the first `kept` of the others are with the room between them, and the
    // overflow where there are others behind it.
    let held = |kept: usize, model_width: f32| {
        let behind = kept < rest.len() || !menus.is_empty();
        let count = usize::from(send.is_some()) + usize::from(model.is_some()) + kept + usize::from(behind);
        let words: f32 = rest[..kept].iter().map(|item| item.width).sum();
        send.unwrap_or(0.0) + model_width + words + if behind { more } else { 0.0 } + GAP * count.saturating_sub(1) as f32
    };
    let kept = (0..=rest.len()).rev().find(|&kept| held(kept, whole) <= width + EPS).unwrap_or(0);
    // Not even the send and the model made it: the model says less, the word of how much it thinks first.
    let (model_width, without) = match bare {
        Some(bare) if held(kept, whole) > width + EPS => (bare, true),
        _ => (whole, false),
    };
    // And if that is not enough, the model is as wide as what is left, and no less than its least.
    let cut = (held(kept, model_width) > width + EPS)
        .then(|| (model_width - (held(kept, model_width) - width)).max(MODEL_LEAST.min(model_width)));

    let mut shown: Vec<Slot> = rest[..kept].iter().map(|item| item.slot).collect();
    shown.extend(send.map(|_| Slot::Send));
    shown.extend(model.map(|_| Slot::Model));
    let behind = in_order(rest[kept..].iter().map(|item| item.slot).chain(menus.iter().copied()).collect());
    if !behind.is_empty() {
        shown.push(Slot::More);
    }
    if let Some(chip) = left
        && kept == rest.len()
        && cut.is_none()
        && !without
        && held(kept, model_width) + GAP + chip <= width + EPS
    {
        shown.push(Slot::Left);
    }
    let mut chain = None;
    if let Some(wide) = place
        && kept == rest.len()
        && cut.is_none()
        && !without
    {
        // What the others leave, the gap before the chain taken: it has all of it, cut to it where its words are longer.
        let used = held(kept, model_width) + if shown.contains(&Slot::Left) { GAP + left.unwrap_or(0.0) } else { 0.0 };
        let room = width - used - GAP;
        if room + EPS >= WHERE_LEAST.min(wide) {
            shown.push(Slot::Where);
            chain = (wide > room + EPS).then(|| room.max(0.0));
        }
    }
    Plan { rows: vec![in_order(shown)], behind, model: cut, bare: without, chain }
}

/// How many controls a plan keeps in the bar: the overflow, the chain, the chip of the plan that is left, the chip of the place and the chips of what the Thread was given are not counted, for
/// they stand where the rest leave room.
fn kept_of(plan: &Plan) -> usize {
    plan.rows.concat().into_iter().filter(|slot| !matches!(slot, Slot::More | Slot::Where | Slot::Left | Slot::Place | Slot::Given(_))).count()
}

/// Whether the chip of the access is drawn with its picture alone, `compact` points wide (`Entry::compact`): the bar keeps MORE of its controls with it so than with the words
/// of the level. Where the words fit as well, or where the picture does not bring one more control in, it stays whole, so a chip that has room for its words never says less. And a
/// bar that is widened never has fewer controls than a narrower one: of the two plans the one that keeps more is drawn, and where they keep the same the controls are the same.
pub(super) fn compact_helps(width: f32, items: &[Item], compact: f32, bare: Option<f32>) -> bool {
    if !items.iter().any(|item| item.slot == Slot::Mode) {
        return false;
    }
    let narrow: Vec<Item> = items.iter().map(|item| if item.slot == Slot::Mode { Item { slot: item.slot, width: compact } } else { *item }).collect();
    kept_of(&plan_with_bare(width, &narrow, bare)) > kept_of(&plan_with_bare(width, items, bare))
}

// ---- the one row ----------------------------------------------------------------------------------------------------------------

/// What the card has when it is ONE ROW, for a bar `width` wide: the `+` at the left, as it is the first of the stacked card's bar, but `field::SIDE` in
/// from the card's edge, where the words of every row of the Thread begin (`field::PLUS_INSET`); the words after it, with all the room that the controls
/// leave them; and at the right the chip of the model, the voice and the send (the owner's A910, way C: the model is in the card's row), the last of them ending as far in from the
/// bar's room as the `+` begins (`field::SEND_INSET`, his A1037g), so that the round buttons at the two ends stand one distance from the card's two edges.
#[derive(Debug, PartialEq)]
pub(super) struct OneRow {
    /// The bar's own plan, one row of it: the `+` first where the bar has one (a Thread on another computer cannot attach), the model, the voice and the send; never the
    /// words, which stand between the `+` and the model (`Bar::place_one_row`).
    pub plan: Plan,
    /// How wide the words' room is, the kit's padding at its sides included, in points.
    pub text: f32,
    /// Whether this is a row at all: the words have `field::TEXT_FLOOR` with the model's chip as short as it can be said.
    pub fits: bool,
    /// How the chip of the model is drawn in this row.
    pub form: Form,
}

/// The one row for a bar `width` wide whose controls are `items` (the `+` among them, the words not) and whose model's chip can also be said in `short`. The chip is as WHOLE
/// as it can be while the words keep `field::TEXT_LEAST`: where they would not, the chip says its mark and its level only, and where they still would not, its mark alone;
/// and the row is the row (`fits`) wherever the words keep `field::TEXT_FLOOR` after that. Nothing of the row is ever put behind an overflow: the `+`, the model, the voice
/// and the send are always in it.
pub(super) fn one_row(width: f32, items: &[Item], short: Option<Short>) -> OneRow {
    let wide = |slot: Slot| items.iter().find(|item| item.slot == slot).map(|item| item.width);
    let lead = wide(Slot::Attach).map(|attach| field::PLUS_INSET + attach + GAP);
    // The last control of the row ends `field::SEND_INSET` in from the bar's room, as the `+` begins `field::PLUS_INSET` in from it (his A1037g): that much is not the words'. A row with nothing at
    // its right (no model, no voice, no send) has the words to the bar's edge.
    let tail = if [Slot::Model, Slot::Voice, Slot::Send].into_iter().any(|slot| wide(slot).is_some()) { field::SEND_INSET } else { 0.0 };
    // What is at the right of the words besides the model, each with the gap before it (the first is the gap between the words and it).
    let others: f32 = [Slot::Voice, Slot::Send].into_iter().filter_map(wide).map(|each| GAP + each).sum();
    let forms: Vec<(Form, f32)> = wide(Slot::Model).map_or_else(Vec::new, |whole| {
        let mut forms = vec![(Form::Whole, whole)];
        if let Some(short) = short {
            if let Some(level) = short.level.filter(|&level| level + EPS < whole) {
                forms.push((Form::Level, level));
            }
            let last = forms.last().map_or(whole, |form| form.1);
            if short.mark + EPS < last {
                forms.push((Form::Mark, short.mark));
            }
        }
        forms
    });
    let room = |model: f32| width - lead.unwrap_or(0.0) - tail - others - model;
    let mut chosen = forms.iter().find(|(_, each)| room(GAP + each) + EPS >= field::TEXT_LEAST).or_else(|| forms.last()).copied();
    // Where the chip fits whole and the model has a longer name than it says, the name is said by the room that the words can spare (they keep their least), up to the name whole.
    let mut cut = None;
    if let Some((Form::Whole, whole)) = chosen
        && let Some((grown, needs_cut)) = grown(whole, short, room(GAP) - field::TEXT_LEAST)
    {
        chosen = Some((Form::Full, grown));
        cut = needs_cut.then_some(grown);
    }
    let text = room(chosen.map_or(0.0, |(_, each)| GAP + each));
    let fits = text + EPS >= field::TEXT_FLOOR;
    let mut row: Vec<Slot> = Vec::new();
    row.extend(lead.map(|_| Slot::Attach));
    row.extend(chosen.map(|_| Slot::Model));
    row.extend([Slot::Voice, Slot::Send].into_iter().filter(|slot| wide(*slot).is_some()));
    let plan = Plan { rows: vec![row], behind: Vec::new(), model: cut, bare: false, chain: None };
    OneRow { plan, text, fits, form: chosen.map_or(Form::Whole, |(form, _)| form) }
}

/// How wide the chip of the model is where it says its name whole instead of what the short chip says (`Form::Full`), and whether the layout has to cut the name to that width:
/// the chip that fits as it is takes the room that is left (`most`, the widest it may be), up to its name whole. None where the model has no longer name (`Short::full`), or the
/// room is no more than the chip has.
fn grown(whole: f32, short: Option<Short>, most: f32) -> Option<(f32, bool)> {
    let full = short?.full.filter(|&full| full > whole + EPS)?;
    (most > whole + EPS).then(|| (full.min(most), full > most + EPS))
}

/// The bar of the STACKED card when every control of it stands in ONE row, the model's chip as whole as the room lets it be: the `+` at the left and the model, the voice and
/// the send at the right. None where the bar has a control that is not one of these (the planner of `plan_with_bare` has those), or where even the model's mark alone leaves one out
/// (a bar under `STACK_LEAST`, which is a pane that gives up).
pub(super) fn stacked_forms(width: f32, items: &[Item], short: Option<Short>) -> Option<(Plan, Form)> {
    if items.iter().any(|item| !matches!(item.slot, Slot::Attach | Slot::Model | Slot::Voice | Slot::Send | Slot::More)) {
        return None;
    }
    let wide = |slot: Slot| items.iter().find(|item| item.slot == slot).map(|item| item.width);
    let whole = wide(Slot::Model)?;
    let others: f32 = [Slot::Attach, Slot::Voice, Slot::Send].into_iter().filter_map(wide).sum::<f32>();
    let count = 1 + [Slot::Attach, Slot::Voice, Slot::Send].into_iter().filter(|slot| wide(*slot).is_some()).count();
    let held = |model: f32| others + model + GAP * (count - 1) as f32;
    let mut forms = vec![(Form::Whole, whole)];
    if let Some(short) = short {
        forms.extend(short.level.filter(|&level| level + EPS < whole).map(|level| (Form::Level, level)));
        let last = forms.last().map_or(whole, |form| form.1);
        if short.mark + EPS < last {
            forms.push((Form::Mark, short.mark));
        }
    }
    let (mut form, each) = forms.into_iter().find(|&(_, each)| held(each) <= width + EPS)?;
    // The same as in the one row: the chip that fits whole says a longer name by the room that is left, cut at it by the layout where the name is longer.
    let mut cut = None;
    if form == Form::Whole
        && let Some((grown, needs_cut)) = grown(each, short, width - held(0.0))
    {
        form = Form::Full;
        cut = needs_cut.then_some(grown);
    }
    let mut row: Vec<Slot> = Vec::new();
    row.extend(wide(Slot::Attach).map(|_| Slot::Attach));
    row.push(Slot::Model);
    row.extend([Slot::Voice, Slot::Send].into_iter().filter(|slot| wide(*slot).is_some()));
    Some((Plan { rows: vec![row], behind: Vec::new(), model: cut, bare: false, chain: None }, form))
}

/// How many rows the bar of the card has when it is `width` wide: one wherever all of its controls stand in it with the model as its mark alone (`STACK_LEAST`), else what `rows`
/// says for the planner that has an overflow. This is all that decides it, so that the bar can be asked how high it is before a control of it has been measured.
pub(super) fn card_rows(width: f32, model: bool) -> usize {
    if model && width + EPS >= STACK_LEAST { 1 } else { rows(width, model) }
}

/// What the bar measured of its controls in the frame that it was last drawn in: how wide it was, and how wide each control is as wide as
/// its words (the chip of the model also without the word of how much it thinks). The card reads it to say what shape it is
/// (`field::shape`) before the bar of this frame is made: the widths are the controls' own, measured, and none is guessed, but they are
/// the last frame's, so the bar asks for another frame when they change (`Bar::remember`).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Measured {
    pub width: f32,
    pub items: Vec<Item>,
    pub bare: Option<f32>,
    /// How wide the chip of the model is in its two shorter forms (`one_row`).
    pub short: Option<Short>,
    /// Whether the chain of where the Thread works stood in the foot line as it was planned: the room of an empty Thread says the path once, in the foot line where the chain
    /// stands (`branch_chip::CHAIN_FROM` is 0: at every width, shrinking from the right) and in the row over the field where it does not (`ChatView::shows_room_row`).
    pub chain: bool,
}

impl Measured {
    /// Whether `other` is the same measure: widths that are less than a quarter of a point apart are the same width.
    fn same_as(&self, other: &Measured) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 0.25;
        near(self.width, other.width)
            && self.bare.is_some() == other.bare.is_some()
            && self.bare.zip(other.bare).is_none_or(|(a, b)| near(a, b))
            && self.short.is_some() == other.short.is_some()
            && self.short.zip(other.short).is_none_or(|(a, b)| {
                near(a.mark, b.mark)
                    && a.level.is_some() == b.level.is_some()
                    && a.level.zip(b.level).is_none_or(|(x, y)| near(x, y))
                    && a.full.is_some() == b.full.is_some()
                    && a.full.zip(b.full).is_none_or(|(x, y)| near(x, y))
            })
            && self.chain == other.chain
            && self.items.len() == other.items.len()
            && self.items.iter().zip(&other.items).all(|(a, b)| a.slot == b.slot && near(a.width, b.width))
    }

    /// The bar of a card that no frame has drawn yet, in a bar `width` wide: the `+`, the voice and the send (the model's chip is measured by the first frame that draws it). The
    /// first frame is decided from it, and the next from what was drawn.
    pub(super) fn typical(width: f32) -> Measured {
        let items = [(Slot::Attach, HEIGHT), (Slot::Voice, HEIGHT), (Slot::Send, HEIGHT)].into_iter().map(|(slot, width)| Item { slot, width }).collect();
        Measured { width, items, bare: None, short: None, chain: false }
    }
}

/// Where the bar writes what it measured, for the card to read in the next frame.
pub(super) type Seen = Rc<RefCell<Option<Measured>>>;

// ---- the bar that is drawn -------------------------------------------------------------------------------------------------------

/// What is behind the overflow, as the bar last planned it: the menu of the overflow is made when it opens and lists what is behind it
/// then. The bar writes it in the frame that it is drawn, and the menu reads it.
pub(super) type Behind = Rc<RefCell<Vec<Slot>>>;

/// What a frame knows of the settings of the Thread (`ChatView::footer_frame`): what the rule of the bar is given, what it says is worth a chip, and the rows below the
/// second hairline of the model's menu. It is made once for the frame, and the model's chip (in the card's bar) and the foot line read it.
pub(super) struct Frame {
    pub(super) setup: calm_rows::Setup,
    pub(super) calm: calm::Calm,
    pub(super) extras: Rc<Vec<model_menu::Extra>>,
}

/// How a control is listed in the menu of the overflow when it is behind it: the rows of its own menu, or one row for a control that has
/// none.
type Listing = Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;

/// A control of the bar, drawn by whoever made it: the bar only says where it stands, and whether.
pub(super) struct Entry {
    slot: Slot,
    element: AnyElement,
    listing: Option<Listing>,
    /// The same control without the word of how much it thinks, for the chip of the model (`plan_with_bare`): measured every frame and
    /// drawn in place of `element` only where the room is short.
    bare: Option<AnyElement>,
    /// The same control with its picture alone, for the chip of the access (`compact_helps`): drawn in place of `element` where that keeps more of the bar.
    compact: Option<AnyElement>,
    /// The chip of the model with its mark and its level only, and with its mark alone (`one_row`): drawn in place of `element` where the words of the field need the room.
    level: Option<AnyElement>,
    mark: Option<AnyElement>,
    /// The chip of a model whose name is longer than `element` says it, with the name whole (`Form::Full`): drawn in place of `element` where the row has room for more of the name.
    full: Option<AnyElement>,
}

impl Entry {
    pub(super) fn new(slot: Slot, element: AnyElement) -> Self {
        Entry { slot, element, listing: None, bare: None, compact: None, level: None, mark: None, full: None }
    }

    /// What the chip of a model with a long name is made as where its row has room for the name (`Form::Full`): the same control with the same names and the same menu (they share
    /// their state), saying more of the name than `element` does.
    pub(super) fn with_room(mut self, element: Option<AnyElement>) -> Self {
        self.full = element;
        self
    }

    /// What the control is made as where the bar has no room for its words and has for its picture: the same control, with the same names and the same menu (the two share
    /// their state), that says its words in a tip instead.
    pub(super) fn compact(mut self, element: AnyElement) -> Self {
        self.compact = Some(element);
        self
    }

    /// What the chip of the model is made as where the card gives the words the room (`one_row`): the mark with the level only (none for a model that says no level) and the
    /// mark alone. The same control with the same names and the same menu (they share their state), saying less.
    pub(super) fn shorter(mut self, level: Option<AnyElement>, mark: AnyElement) -> Self {
        self.level = level;
        self.mark = Some(mark);
        self
    }

    /// What the control is made as where the bar has no room for all of it: it stands for the same control, with the same names and the
    /// same menu (the two share their state), and only says less.
    pub(super) fn without_effort(mut self, element: AnyElement) -> Self {
        self.bare = Some(element);
        self
    }

    /// Where it stands in the bar.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn slot(&self) -> Slot {
        self.slot
    }

    /// How the control is listed behind the overflow where it did not fit. A menu that the control opens is that menu's rows, so that
    /// the overflow offers what the control would have: the same choices, the same words, the same names for a script.
    pub(super) fn listed(mut self, rows: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static) -> Self {
        self.listing = Some(Rc::new(rows));
        self
    }
}

/// The row of controls under the field. Each frame it asks every control how wide it is as wide as its words, plans (`plan`) for the room
/// it was given, and draws the controls that the plan has where the plan puts them; the others are measured and not drawn. So the
/// controls are not wrapped by a layout that cannot know, and nothing is a frame late.
pub(super) struct Bar {
    entries: Vec<Entry>,
    behind: Behind,
    /// Where what the bar measures in this frame is written, for the shape of the card in the next.
    seen: Seen,
    /// Whether the bar is the whole of the card's one row: it has the text among its entries, is as high as the card, and puts the `+` at its
    /// left, the text after it and every other control at its right.
    one_row: bool,
    /// Whether the bar is the FOOT row under the card (`Bar::new` says it): the access, the chain of where the Thread works and the other settings at the left, the model, the plan
    /// that is left and the ring at the right.
    foot: bool,
    /// How far in from its right edge the row ends its right controls (the ring) where it has the room, in design points: `field::SEND_INSET` under the one row, whose Send ends there (his A1037g),
    /// and 0 under the stacked card. It is SOFT: the plan is made for the whole width of the bar, so no chip goes behind the overflow for these points, and a row whose controls fill the bar gives them
    /// back to the chips, as many as it has not to spare (`Bar::prepaint`).
    soft: f32,
}

impl Bar {
    /// The bar of these controls, and the overflow that goes with it. `foot` says that it is the foot row under the card (the controls that are not the writing, in the order of
    /// `Slot::foot_order`) and not the card's own row: the two each have an overflow, and the overflow of one must not be the other's list (see `more_button`).
    pub(super) fn new(mut entries: Vec<Entry>, behind: Behind, seen: Seen, theme: Theme, foot: bool, cx: &mut Context<ChatView>) -> Self {
        let lists: Vec<(Slot, Listing)> = entries.iter().filter_map(|entry| entry.listing.clone().map(|rows| (entry.slot, rows))).collect();
        entries.push(Entry::new(Slot::More, more_button(theme, more_menu(behind.clone(), lists), foot, cx)));
        entries.sort_by_key(|entry| entry.slot);
        let one_row = entries.iter().any(|entry| entry.slot == Slot::Text);
        Bar { entries, behind, seen, one_row, foot, soft: 0.0 }
    }

    /// The bar with its right controls kept `inset` points in from its right edge where the row has the room for them, and as far in as the row has to spare where it has less (`soft`).
    pub(super) fn soft_end(mut self, inset: f32) -> Self {
        self.soft = inset;
        self
    }
}

impl IntoElement for Bar {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Bar {
    type RequestLayoutState = ();
    /// Which controls were placed, to be drawn.
    type PrepaintState = Vec<usize>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, _: &mut App) -> (LayoutId, ()) {
        // As wide as the room it is given, and as high as the rows that the room makes: that is all that `rows` needs to know of it.
        let model = self.entries.iter().any(|entry| entry.slot == Slot::Model);
        let (one_row, foot) = (self.one_row, self.foot);
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.flex_shrink = 0.0;
        let layout = window.request_measured_layout(style, move |known, available, _, _| {
            let width = known.width.or(match available.width {
                AvailableSpace::Definite(width) => Some(width),
                AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
            });
            let count = width.map_or(1, |width| card_rows(crate::scale::design(f32::from(width)), model));
            // The one row is as high as the card; its controls are 24 in it, centred, and the text is as high as the row. The foot line is one line of 20 under the card.
            let high = if foot { field::FOOT_ROW } else if one_row { field::ONE_ROW } else { height(count) };
            size(width.unwrap_or_default(), px(high))
        });
        (layout, ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> Vec<usize> {
        let mut placed = Vec::new();
        if bounds.size.width <= gpui_kit::px(0.0) {
            return placed;
        }
        // Every control says how wide it is as wide as its words; the plan is made in design points, the units of the chrome.
        let factor = crate::scale::factor();
        let natural = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        // The text of the one row says nothing of how wide it is: it is given what the controls leave (`place_one_row`).
        let mut sizes: Vec<_> = self
            .entries
            .iter_mut()
            .map(|entry| if entry.slot == Slot::Text { Default::default() } else { entry.element.layout_as_root(natural, window, cx) })
            .collect();
        let items: Vec<Item> = self
            .entries
            .iter()
            .zip(&sizes)
            .filter(|(entry, _)| entry.slot != Slot::Text)
            .map(|(entry, size)| Item { slot: entry.slot, width: f32::from(size.width) / factor })
            .collect();
        let slots: Vec<Slot> = self.entries.iter().map(|entry| entry.slot).collect();
        let at = |slot: Slot| slots.iter().position(|&known| known == slot);
        let bare = at(Slot::Model)
            .and_then(|ix| self.entries[ix].bare.as_mut())
            .map(|bare| f32::from(bare.layout_as_root(natural, window, cx).width) / factor);
        // The chip of the model also says less: the mark with the level, and the mark alone (`one_row`).
        let short = at(Slot::Model).and_then(|ix| {
            let entry = &mut self.entries[ix];
            let mark = entry.mark.as_mut().map(|mark| f32::from(mark.layout_as_root(natural, window, cx).width) / factor)?;
            let level = entry.level.as_mut().map(|level| f32::from(level.layout_as_root(natural, window, cx).width) / factor);
            let full = entry.full.as_mut().map(|full| f32::from(full.layout_as_root(natural, window, cx).width) / factor);
            Some(Short { level, mark, full })
        });
        let compact = at(Slot::Mode)
            .and_then(|ix| self.entries[ix].compact.as_mut())
            .map(|compact| f32::from(compact.layout_as_root(natural, window, cx).width) / factor);
        // The chain of a narrow Thread in a worktree, whose last word is a fixed one, also has its picture alone (`branch_chip::where_entry`): drawn where the word does not fit.
        let picture = at(Slot::Where).and_then(|ix| self.entries[ix].compact.as_mut()).map(|picture| f32::from(picture.layout_as_root(natural, window, cx).width) / factor);
        let width = f32::from(bounds.size.width) / factor;
        // The chip of the access that has no room for its words and has for its picture says the picture alone (`compact_helps`). The one row is the bar of chips that all
        // stand whole, so it is never compact there; what the card remembers of the bar (`Measured`) is the chips whole in both.
        let narrow = (!self.one_row).then_some(compact).flatten().filter(|&compact| compact_helps(width, &items, compact, bare));
        let planned: Vec<Item> = match narrow {
            Some(compact) => items.iter().map(|item| if item.slot == Slot::Mode { Item { slot: item.slot, width: compact } } else { *item }).collect(),
            None => items.clone(),
        };
        // The one row plans the controls, the `+` among them, for the room that the words leave; the bar of the stacked card has all of its width, and puts all of its controls in
        // one row with the model as whole as it can be (`stacked_forms`) where it has no other kind of control.
        let mut form = Form::Whole;
        let plan = if self.one_row {
            let row = one_row(width, &planned, short);
            form = row.form;
            row.plan
        } else if !self.foot && let Some((plan, chosen)) = stacked_forms(width, &planned, short) {
            form = chosen;
            plan
        } else {
            plan_with_bare(width, &planned, bare)
        };
        let (plan, picture_chain) = match picture {
            Some(picture) => replanned_with_picture(plan, width, &planned, bare, picture),
            None => (plan, false),
        };
        // The place that has no room for its words and has for its picture says the picture alone (`replanned_with_place_picture`).
        let place_picture = at(Slot::Place).and_then(|ix| self.entries[ix].compact.as_mut()).map(|picture| f32::from(picture.layout_as_root(natural, window, cx).width) / factor);
        let (plan, picture_place) = match place_picture {
            Some(picture) => replanned_with_place_picture(plan, width, &planned, bare, picture),
            None => (plan, false),
        };
        *self.behind.borrow_mut() = plan.behind.clone();
        self.remember(Measured { width, items: items.clone(), bare, short, chain: plan.rows.iter().any(|row| row.contains(&Slot::Where)) }, window);
        // The chip of the model that says less where the words of the field need the room, or more of its name where the row has room for it (`one_row`, `stacked_forms`).
        if form != Form::Whole
            && let Some(ix) = at(Slot::Model)
        {
            let shorter = match form {
                Form::Level => self.entries[ix].level.take(),
                Form::Full => self.entries[ix].full.take(),
                _ => self.entries[ix].mark.take(),
            };
            if let Some(shorter) = shorter {
                self.entries[ix].element = shorter;
                sizes[ix] = self.entries[ix].element.layout_as_root(natural, window, cx);
            }
        }
        if narrow.is_some()
            && let Some(ix) = at(Slot::Mode)
            && let Some(compact) = self.entries[ix].compact.take()
        {
            self.entries[ix].element = compact;
            sizes[ix] = self.entries[ix].element.layout_as_root(natural, window, cx);
        }
        // A model that has no room for all it says gives up the word of how much it thinks first.
        if plan.bare
            && let Some(ix) = at(Slot::Model)
            && let Some(bare) = self.entries[ix].bare.take()
        {
            self.entries[ix].element = bare;
            sizes[ix] = self.entries[ix].element.layout_as_root(natural, window, cx);
        }
        // A model that is still wider than its row is made as wide as the row, and says less of its name.
        if let (Some(cut), Some(ix)) = (plan.model, at(Slot::Model)) {
            let room = size(AvailableSpace::Definite(gpui_kit::px(cut * factor)), AvailableSpace::MaxContent);
            sizes[ix] = self.entries[ix].element.layout_as_root(room, window, cx);
        }
        // The chain that has its picture alone, where the plan was made for the picture, is drawn as the picture.
        if picture_chain
            && let Some(ix) = at(Slot::Where)
            && let Some(picture) = self.entries[ix].compact.take()
        {
            self.entries[ix].element = picture;
            sizes[ix] = self.entries[ix].element.layout_as_root(natural, window, cx);
        }
        // The place that has its picture alone, where the plan was made for the picture, is drawn as the picture.
        if picture_place
            && let Some(ix) = at(Slot::Place)
            && let Some(picture) = self.entries[ix].compact.take()
        {
            self.entries[ix].element = picture;
            sizes[ix] = self.entries[ix].element.layout_as_root(natural, window, cx);
        }
        // The chain that is wider than the room it was left is made as wide as the room: its parts give up their letters, the branch first.
        if let (Some(cut), Some(ix)) = (plan.chain, at(Slot::Where)) {
            let room = size(AvailableSpace::Definite(gpui_kit::px(cut * factor)), AvailableSpace::MaxContent);
            sizes[ix] = self.entries[ix].element.layout_as_root(room, window, cx);
        }
        if self.one_row {
            return self.place_one_row(&plan, bounds, &mut sizes, &slots, window, cx);
        }
        let gap = gpui_kit::px(GAP * factor);
        let (foot, soft) = (self.foot, self.soft * factor);
        // The foot line is one line of 20 under the card, its chips as high as it; the card's bar is a row of 24.
        let row_height = gpui_kit::px(crate::scale::lens(if foot { field::FOOT_ROW } else { HEIGHT }));
        let row_gap = gpui_kit::px(crate::scale::lens(GAP));
        let right_of = move |slot: Slot| if foot { slot.foot_right() } else { slot.right() };
        for (number, row) in plan.rows.iter().enumerate() {
            let mut row = row.clone();
            if foot {
                row.sort_by_key(|slot| slot.foot_order());
            }
            // A slot that the plan names and no control stands for takes no room and no gap (the plan of the foot row does not name the send, which it has none of: `plan_core`).
            row.retain(|slot| at(*slot).is_some());
            let top = bounds.origin.y + (row_height + row_gap) * number as f32;
            let mut put = |slot: Slot, x: Pixels, window: &mut Window, cx: &mut App| {
                let Some(ix) = at(slot) else { return };
                // Each control is in the middle of the row, whatever its height.
                let origin = point(x, top + (row_height - sizes[ix].height) / 2.0);
                self.entries[ix].element.prepaint_at(origin, window, cx);
                placed.push(ix);
            };
            // The left is laid out from the left edge, and the right from the right edge, which is where the send is.
            let mut x = bounds.origin.x;
            for &slot in row.iter().filter(|slot| !right_of(**slot)) {
                let width = at(slot).map_or(gpui_kit::px(0.0), |ix| sizes[ix].width);
                put(slot, x, window, cx);
                x += width + gap;
            }
            // The right controls end `soft` in from the bar's edge where the row has that much to spare after its controls and the gaps between them, and as far in as it has where it has less: the plan
            // above was made for the whole width, so these points never put a chip behind the overflow, and a row that is full is full to its edge.
            let used = row.iter().map(|&slot| at(slot).map_or(0.0, |ix| f32::from(sizes[ix].width))).sum::<f32>() + f32::from(gap) * row.len().saturating_sub(1) as f32;
            let mut end = bounds.origin.x + bounds.size.width - gpui_kit::px(soft.min(f32::from(bounds.size.width) - used).max(0.0));
            let mut right = Vec::new();
            for &slot in row.iter().rev().filter(|slot| right_of(**slot)) {
                let width = at(slot).map_or(gpui_kit::px(0.0), |ix| sizes[ix].width);
                end -= width;
                right.push((slot, end));
                end -= gap;
            }
            // Put from the left to the right, as the bar is read: the Tab key visits the controls in the order they were put in.
            for (slot, x) in right.into_iter().rev() {
                put(slot, x, window, cx);
            }
        }
        placed
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        placed: &mut Vec<usize>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for &ix in placed.iter() {
            self.entries[ix].element.paint(window, cx);
        }
    }
}

/// The least that the list behind the overflow is wide: a menu of a setting is about this wide, and a list of several is not narrower.
const LIST_LEAST: f32 = 260.0;
/// The most that it is wide: the widest menu that it can hold (the mode's, with its notes) fits in it.
const LIST_MOST: f32 = 352.0;
/// The most that it is high before it scrolls: the menus of a ring, two settings and a mode are taller than a pane that is short.
const LIST_HIGH: f32 = 360.0;

/// The list behind the overflow: the menus of the controls that did not fit, one after the other with a rule between, in the order of the
/// bar. What is behind it is what the bar planned for the frame before the menu was opened.
fn more_menu(behind: Behind, lists: Vec<(Slot, Listing)>) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, window, cx| {
        let left_out = behind.borrow().clone();
        let mut menu = menu;
        let mut first = true;
        for (slot, rows) in &lists {
            if !left_out.contains(slot) {
                continue;
            }
            if !first {
                menu = menu.item(PopupMenuItem::separator());
            }
            menu = rows(menu, window, cx);
            first = false;
        }
        // Each menu sets its own size; the list is as wide as the widest of them and scrolls where it is tall.
        menu.min_w(px(LIST_LEAST)).max_w(px(LIST_MOST)).max_h(px(LIST_HIGH)).scrollable(true)
    }
}

/// The overflow: three dots on a round button as high as the bar, that opens the list upward over itself. It is not there while the
/// controls all fit (the bar does not place it), and it is the only control that the bar adds to what the window makes.
fn more_button(theme: Theme, menu: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static, foot: bool, cx: &mut Context<ChatView>) -> AnyElement {
    // The card's bar and the foot row each make an overflow, whether they draw it or not (a control is measured before the plan says where it stands), and the library keeps the list
    // that a button opens, and whether it is open, by the button's id: two buttons of one id are one list, built by the bar that was measured first, so the foot's three dots opened
    // the card's list, which has nothing behind it. Each has an id of its own; the name that a script knows the dots by is `chat-more` in both.
    let (id, menu_id) = if foot { ("chat-foot-more", "chat-foot-more-menu") } else { ("chat-more", "chat-more-menu") };
    // The dots of the foot line are a chip of its one kind (`field::foot_ink`): no fill at rest or under the pointer, and the ink that lights up with it.
    let look = if foot {
        field::foot_variant(theme, cx)
    } else {
        ButtonCustomVariant::new(cx)
            .color(transparent_black())
            .foreground(theme.text_dim)
            .hover(design::hover(&theme, Tone::Raised))
            .active(design::pressed(&theme, Tone::Raised))
    };
    // Made as the round buttons of `widgets::round_button` are, which cannot open a menu: the library draws the picture at three quarters
    // of the size it is given, so this makes it half of the button.
    let size = if foot { field::FOOT_CHIP } else { MORE };
    let button = Button::new(menu_id)
        .custom(look)
        .icon(Icon::empty().path(assets::MORE))
        .with_size(Size::Size(px(size * 2.0 / 3.0)))
        .shaped(crate::design::Form::Press)
        .size(px(size))
        .p_0()
        .cursor_pointer()
        .tab_stop(true)
        .key_context(crate::controls::stop_context("chat-more"));
    let button = if foot { field::foot_chip(button, theme) } else { button };
    // Its tooltip is not drawn over the list it opens: the list says what the dots are (`widgets::TipGate`).
    let wrapper = widgets::list_button(id, button, Anchor::BottomLeft, menu, widgets::tip(tr!("More"), Some(tr!("What did not fit in this width")), None, theme));
    named(wrapper, || "chat-more".to_string()).into_any_element()
}

/// The `+` as a row of the list, for a bar that has no room for it.
fn attach_row(view: &WeakEntity<ChatView>) -> PopupMenuItem {
    let view = view.clone();
    crate::controls::menu_item(move |_, _| named(div().w_full().text_size(px(MENU_WORDS)).child(tr!("Attach files")), || "chat-more-attach".to_string()))
        .on_click(move |_, _, cx| {
            view.update(cx, |this, cx| this.pick_files(cx)).ok();
        })
}

/// A plugin's button as a row of the list, for a bar that has no room for it: the button's words and the plugin's name beside them.
fn plugin_row(view: &WeakEntity<ChatView>, action: &ComposerAction) -> PopupMenuItem {
    let (view, plugin, command) = (view.clone(), action.plugin.clone(), action.action.clone());
    let words = SharedString::from(format!("{} \u{b7} {}", action.title, action.plugin_name));
    let name = format!("chat-more-{}", action.probe.trim_start_matches("composer-"));
    crate::controls::menu_item(move |_, _| {
        let name = name.clone();
        named(div().w_full().text_size(px(MENU_WORDS)).child(words.clone()), move || name.clone())
    })
    .on_click(move |_, _, cx| {
        let (plugin, action) = (plugin.clone(), command.clone());
        view.update(cx, |_, cx| cx.emit(ChatEvent::PluginAction { plugin, action })).ok();
    })
}

/// The voice as a row of the list.
fn voice_row() -> PopupMenuItem {
    crate::controls::menu_item(move |_, _| named(div().w_full().text_size(px(MENU_WORDS)).child(tr!("Dictate")), || "chat-more-voice".to_string()))
        .on_click(|_, _, _| crate::summon::send(crate::summon::Command::Dictate))
}

impl ChatView {
    /// What a frame knows of the settings of the Thread, made once for the card's bar (the chip of the model) and for the foot line (everything else).
    pub(super) fn footer_frame(&self, cx: &mut Context<Self>) -> Frame {
        let view = cx.entity().downgrade();
        let setup = self.setup(cx);
        let facts = setup.facts();
        let calm = calm::plan(&facts);
        let extras = Rc::new(calm_rows::rows(&calm, &facts, &self.card_theme, &view));
        Frame { setup, calm, extras }
    }

    /// The bar of the card: the `+` (`clip`), the model's chip (`model`), the voice and the send (`action`) and, in the one row, the words of the field (`text`), in the places that
    /// `Bar` gives them. The settings, the chain of where the Thread works and the ring of the context are the foot line under the card (`foot_row`): the owner's A868 to A874
    /// took everything that is not the writing out of the card, and his A910 (way C) brought the model's chip back into the card's row, as Cursor's field has it, so that the
    /// field is ONE row whatever the agent has to say about itself.
    pub(super) fn bar(
        &mut self,
        clip: Option<AnyElement>,
        voice: Option<AnyElement>,
        action: AnyElement,
        text: Option<AnyElement>,
        frame: &Frame,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let view = cx.entity().downgrade();
        // A control that the bar leaves out is not drawn, and its box is not where it was: the names are made again by the ones drawn now.
        for name in ["chat-attach", "chat-voice", "chat-model-picker"] {
            forget_named(name);
        }
        let mut entries = Vec::new();
        if let Some(clip) = clip {
            entries.push(Entry::new(Slot::Attach, clip).listed(move |menu, _, _| menu.item(attach_row(&view))));
        }
        entries.extend(self.model_entry(cx, &frame.setup, &frame.extras));
        if let Some(voice) = voice {
            entries.push(Entry::new(Slot::Voice, voice).listed(move |menu, _, _| menu.item(voice_row())));
        }
        entries.push(Entry::new(Slot::Send, action));
        // The words of the field are a control of the bar only where the card is one row (`field::Shape::OneRow`): they stand between the `+` and the model.
        entries.extend(text.map(|text| Entry::new(Slot::Text, text)));
        Bar::new(entries, self.behind.clone(), self.row.seen.clone(), theme, false, cx).into_any_element()
    }

    /// The foot line under the card, the same in an empty Thread and in one with messages (the owner's A868 to A874; Zeron's and Synara's): at the left how freely the agent acts
    /// (what `calm::plan` says is worth a chip) and where the Thread works (`folder > branch` and where it runs), at the right the ring of the context; ONE line of
    /// `field::FOOT_ROW`, with no model in it (A910). Each is drawn as it always was (a chip is a chip and opens its own menu) and is listed behind the overflow as its menu where it
    /// did not fit. None where nothing stands in it. `inset` is how far in from the line's right edge its last control stands where the line has the room (`Bar::soft_end`): `field::SEND_INSET` under
    /// the one row and 0 under the stacked card.
    pub(super) fn foot_row(&mut self, can_compact: bool, inset: f32, frame: &Frame, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        for name in ["chat-usage", "chat-context-ring", "chat-more", "chat-plan-left", "chat-omp-settings", "composer-plugin-", "chat-where", "chat-above-branch", "chat-isolation", "chat-place", "chat-footer-tools", "chat-footer-allow", "chat-footer-no-tools", "chat-footer-door"] {
            forget_named(name);
        }
        let Frame { setup, calm, .. } = frame;
        let mut entries = Vec::new();
        // The status bar is the three first chips of the line: where the Thread works, where the work will run and on what machine. The person can turn it off (`show_status_bar`); the names
        // were forgotten above, so a bar that is off leaves none behind, and the rest of the line is as it was.
        if self.show_status_bar {
            entries.extend(self.where_entry(cx));
            entries.extend(self.isolation_entry(cx));
            entries.extend(self.place_entry(cx));
        }
        // What the Thread was given stands after them, and in the line of a person who turned the status bar off it stands alone: the line is held for it whether anything is in it or not.
        entries.extend(self.given_entries(cx));
        entries.extend(self.settings_entries(cx, setup, calm).unwrap_or_default());
        entries.extend(self.plugin_entries(calm, cx));
        entries.extend(self.ring_entry(setup, calm, can_compact, cx));
        if entries.is_empty() {
            return None;
        }
        Some(Bar::new(entries, self.row.foot_behind.clone(), self.row.foot_seen.clone(), theme, true, cx).soft_end(inset).into_any_element())
    }

    /// The buttons that plugins put in the footer, for a bar that has no menu of the model to hold them (`calm::plan`; otherwise they are
    /// rows of that menu): each a control of the bar after the settings, a round button like the `+`, and each a row of the overflow's
    /// list (the button's words with the plugin's name beside them) where it did not fit. A press tells the window, which runs the
    /// plugin's command for this pane: nothing is typed or sent by it.
    fn plugin_entries(&mut self, calm: &calm::Calm, cx: &mut Context<Self>) -> Vec<Entry> {
        let theme = self.theme;
        let view = cx.entity().downgrade();
        let mut entries = Vec::new();
        for (place, action) in self.plugin_actions.iter().enumerate() {
            if !calm.has(Slot::Plugin(place)) {
                continue;
            }
            let (plugin, command, name) = (action.plugin.clone(), action.action.clone(), action.probe.clone());
            let button = named(
                round_button(("chat-plugin", place), action.icon, theme, field::FOOT_CHIP)
                    .stop(format!("chat-plugin-{place}"))
                    .tooltip(widgets::tip_with(action.title.clone(), tr_f!("Plugin \u{b7} {}", action.plugin_name), theme))
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        cx.emit(ChatEvent::PluginAction { plugin: plugin.clone(), action: command.clone() });
                    })),
                move || name.clone(),
            );
            let (view, action) = (view.clone(), action.clone());
            entries.push(Entry::new(Slot::Plugin(place), button.into_any_element()).listed(move |menu, _, _| menu.item(plugin_row(&view, &action))));
        }
        entries
    }

    /// The ring of the context as a control of the bar, with its menu for the list of the overflow: what the session has used of its
    /// window, and the one thing to do about a window that fills up. None while the rule has it out of the bar (`calm::RING_FROM`: the
    /// row of the model's menu says it then) and where the agent says nothing of its context.
    fn ring_entry(&mut self, setup: &calm_rows::Setup, calm: &calm::Calm, can_compact: bool, cx: &mut Context<Self>) -> Option<Entry> {
        if !calm.has(Slot::Ring) {
            return None;
        }
        let view = cx.entity().downgrade();
        let live = self.card_theme.clone();
        // What the tray offers about compacting is for the agent of this Thread: it has the command or does not, and it is at work on it or not. What Claude said of its last turn's cache is
        // in the tray as rows, under the words of its tip.
        // And, for an agent that says what its context is made of when it is asked (`/context`), the row that asks.
        let (compact, parts) = match self.terminal.read(cx).chat() {
            Some(log) => {
                let talk = crate::chat_offer::Talk::of(log, true);
                (cursor::compact_of(talk.compact_word(), can_compact, cursor::is_compacting(log)), cursor::parts_of(talk.shows_context(), can_compact))
            }
            None => (cursor::Compact::No, cursor::Parts::No),
        };
        let turn = setup.cache.as_ref().map(|_| self.cache_observation(cx).last_request);
        let ring = cursor::usage_ring(setup.usage.as_ref(), turn, compact, parts, live.clone(), &view, setup.cache.as_ref(), cx)?;
        let usage = setup.usage.clone()?;
        Some(Entry::new(Slot::Ring, ring).listed(cursor::usage_menu(usage, turn, compact, parts, live, view)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{COLUMN, S4, field};
    use super::*;

    /// The widths of the controls of a session with five settings (Mode, Model, Effort, Sandbox, Approval): the `+`, the model with how much
    /// it thinks (a name like `Claude Sonnet 4.5 · High`), the mode (`Default`), the sandbox and how it asks (`Sandbox: ...`), the
    /// overflow, the ring, the voice and the send. They are those of a real font, as the scene of the bar measured them (`Model One`
    /// 112, `Default` 90); an agent whose settings have longer words (`Sandbox: Workspace write` is 183) has the last of them behind the
    /// overflow at 860 as well. Mended to the new fact (the controls of the card's row are `HEIGHT`, 24, and were 28): the round buttons are
    /// the bar's own height, as `rows` takes them, so that the planner is given the widths the bar draws.
    fn five_settings() -> Vec<Item> {
        [
            (Slot::Attach, HEIGHT),
            (Slot::Model, 200.0),
            (Slot::Mode, 100.0),
            (Slot::Other(0), 136.0),
            (Slot::Other(1), 126.0),
            (Slot::More, MORE),
            (Slot::Ring, HEIGHT),
            (Slot::Voice, HEIGHT),
            (Slot::Send, HEIGHT),
        ]
        .into_iter()
        .map(|(slot, width)| Item { slot, width })
        .collect()
    }

    /// How wide the bar is in a pane that is `pane` wide: the column's margin on both sides, at most the column, and what the card keeps at
    /// each side of its controls.
    fn bar_in(pane: f32) -> f32 {
        (pane - 2.0 * S4).min(COLUMN) - 2.0 * field::SIDE_CONTROLS
    }

    #[test]
    fn nothing_is_left_out_where_the_bar_has_room_for_all_of_it() {
        let plan = plan(bar_in(860.0), &five_settings());
        assert_eq!(plan.behind, vec![], "an 860 point pane has room for the five settings");
        assert_eq!(plan.model, None);
        assert_eq!(
            plan.rows,
            vec![vec![
                Slot::Attach,
                Slot::Model,
                Slot::Mode,
                Slot::Other(0),
                Slot::Other(1),
                Slot::Ring,
                Slot::Voice,
                Slot::Send
            ]],
            "in the order of the bar, with no overflow where nothing is behind it"
        );
    }

    #[test]
    fn what_does_not_fit_goes_behind_the_overflow_the_other_settings_first() {
        let plan = plan(bar_in(520.0), &five_settings());
        assert_eq!(plan.behind, vec![Slot::Other(0), Slot::Other(1)], "the sandbox and how it asks are the first to go");
        assert_eq!(
            plan.rows,
            vec![vec![Slot::Attach, Slot::Model, Slot::Mode, Slot::More, Slot::Ring, Slot::Voice, Slot::Send]],
            "the overflow stands at the end of the left, where what is behind it would have been"
        );
        assert_eq!(plan.model, None);
    }

    #[test]
    fn a_narrow_pane_keeps_the_send_the_model_and_the_plus_and_the_rest_is_behind_the_overflow() {
        let plan = plan(bar_in(360.0), &five_settings());
        assert_eq!(plan.shown(), vec![Slot::Attach, Slot::Model, Slot::More, Slot::Send]);
        assert_eq!(plan.behind, vec![Slot::Mode, Slot::Other(0), Slot::Other(1), Slot::Ring, Slot::Voice]);
        assert_eq!(plan.rows.len(), 1, "a second row is not how a pane of 360 points makes room");
        assert_eq!(plan.model, None, "the model is as wide as its words where it can be");
    }

    #[test]
    fn at_the_narrowest_one_row_the_model_is_cut_to_what_the_send_and_the_overflow_leave() {
        let width = bar_in(300.0);
        let plan = plan(width, &five_settings());
        assert_eq!(plan.rows, vec![vec![Slot::Model, Slot::More, Slot::Send]], "the model, the overflow and the send, in one row");
        assert_eq!(plan.behind, vec![Slot::Attach, Slot::Mode, Slot::Other(0), Slot::Other(1), Slot::Ring, Slot::Voice]);
        let cut = plan.model.expect("the model is wider than the room that is left");
        assert!((cut + GAP + MORE + GAP + HEIGHT - width).abs() < 0.01, "the model is exactly what is left of the row: {cut} of {width}");
        assert!((MODEL_LEAST..200.0).contains(&cut), "it is cut, and not below its least: {cut}");
    }

    #[test]
    fn the_order_of_keeping_is_the_send_the_model_the_plus_the_mode_the_voice_the_ring_and_then_the_other_settings() {
        // Each step gives the bar the room of one control more than the one before, and what stands in it is what is kept next.
        let items = five_settings();
        let width_of = |slot: Slot| items.iter().find(|item| item.slot == slot).unwrap().width;
        let order = [Slot::Attach, Slot::Mode, Slot::Voice, Slot::Ring, Slot::Other(0), Slot::Other(1)];
        let mut standing = vec![Slot::Model, Slot::Send];
        for next in order {
            // The room the bar has when `next` is the last of what is kept and something is still behind the overflow.
            standing.push(next);
            let behind = standing.len() < 2 + order.len();
            let width: f32 = standing.iter().map(|&slot| width_of(slot)).sum::<f32>()
                + if behind { MORE + GAP } else { 0.0 }
                + GAP * (standing.len() - 1) as f32;
            let plan = plan(width, &items);
            let mut kept: Vec<Slot> = plan.shown().into_iter().filter(|&slot| slot != Slot::More).collect();
            kept.sort();
            let mut want = standing.clone();
            want.sort();
            assert_eq!(kept, want, "with the room for {standing:?}");
            // And one point less takes the last of them away again.
            let less = super::plan(width - 1.0, &items);
            assert!(!less.shown().contains(&next), "{next:?} does not stand in a bar a point too narrow for it: {less:?}");
        }
    }

    #[test]
    fn a_control_that_is_kept_in_a_bar_is_kept_in_a_wider_one() {
        let items = five_settings();
        let mut before: Vec<Slot> = Vec::new();
        for pane in 200..1000 {
            let plan = plan(bar_in(pane as f32), &items);
            let shown: Vec<Slot> = plan.shown().into_iter().filter(|&slot| slot != Slot::More).collect();
            for slot in &before {
                assert!(shown.contains(slot), "{slot:?} stood in a pane that was narrower than {pane} and is not in it: {plan:?}");
            }
            before = shown;
        }
    }

    #[test]
    fn no_row_is_wider_than_the_bar_and_the_send_and_the_model_are_always_in_it() {
        let items = five_settings();
        let of = |slot: Slot| items.iter().find(|item| item.slot == slot).unwrap().width;
        for pane in 140..1000 {
            let width = bar_in(pane as f32);
            let plan = plan(width, &items);
            let shown = plan.shown();
            assert!(shown.contains(&Slot::Send) && shown.contains(&Slot::Model), "the send and the model, at {pane}: {plan:?}");
            assert_eq!(plan.rows.len(), rows(width, true), "the bar's rows are what `rows` says at {pane}");
            assert_eq!(plan.behind.is_empty(), !shown.contains(&Slot::More), "the overflow is there where something is behind it, at {pane}");
            for row in &plan.rows {
                let used: f32 = row
                    .iter()
                    .map(|&slot| if slot == Slot::Model { plan.model.unwrap_or(of(slot)) } else { of(slot) })
                    .sum::<f32>()
                    + GAP * (row.len() - 1) as f32;
                assert!(used <= width + 0.02, "a row of {used} in a bar of {width} at {pane}: {plan:?}");
            }
            for slot in &plan.behind {
                assert!(!shown.contains(slot), "{slot:?} is both shown and behind the overflow at {pane}");
            }
            assert_eq!(shown.len() - usize::from(shown.contains(&Slot::More)) + plan.behind.len(), items.len() - 1, "all that is not the overflow is in the bar or behind it, at {pane}");
        }
    }

    #[test]
    fn the_second_row_is_for_a_bar_too_narrow_for_the_model_the_overflow_and_the_send() {
        let items = five_settings();
        assert_eq!(rows(bar_in(300.0), true), 1, "300 points have the one row");
        // Mended to the new fact (the overflow and the send are 24 each now, so the bar is 152 wide where the model's least, the two gaps and the two buttons are, and it was 160): the
        // pane that has it is 200 points wide (the bar's own room is 48 less), and it was 208.
        assert_eq!(rows(bar_in(200.0), true), 1);
        assert_eq!(rows(bar_in(199.0), true), 2, "below a bar of {} the model has the row to itself", MODEL_LEAST + 2.0 * GAP + MORE + HEIGHT);
        assert_eq!(rows(10.0, false), 1, "with no model, there is nothing that cannot be cut");
        assert_eq!(height(1), HEIGHT);
        assert_eq!(height(2), 2.0 * HEIGHT + GAP);
        let narrow = plan(bar_in(150.0), &items);
        assert_eq!(narrow.rows, vec![vec![Slot::Model], vec![Slot::More, Slot::Send]], "the model, and under it the overflow and the send");
        assert_eq!(narrow.behind, vec![Slot::Attach, Slot::Mode, Slot::Other(0), Slot::Other(1), Slot::Ring, Slot::Voice]);
        let cut = narrow.model.expect("a model of 200 points does not have a row of 102 to itself");
        assert_eq!(cut, bar_in(150.0), "it is cut to the row");
        let alone: Vec<Item> = items.iter().copied().filter(|item| matches!(item.slot, Slot::Model | Slot::Send)).collect();
        assert_eq!(plan(bar_in(150.0), &alone).rows, vec![vec![Slot::Model], vec![Slot::Send]], "no overflow where nothing is behind it");
    }

    #[test]
    fn a_session_without_a_model_or_a_mic_has_what_it_has_and_a_send() {
        // An agent that is not ready has no settings, and a window that cannot hear has no voice.
        let items: Vec<Item> = five_settings().into_iter().filter(|item| matches!(item.slot, Slot::Send | Slot::Attach | Slot::More)).collect();
        let plan = plan(bar_in(140.0), &items);
        assert_eq!(plan.rows, vec![vec![Slot::Attach, Slot::Send]]);
        assert_eq!(plan.model, None);
        let send = [Item { slot: Slot::Send, width: HEIGHT }, Item { slot: Slot::More, width: MORE }];
        assert_eq!(super::plan(bar_in(140.0), &send).rows, vec![vec![Slot::Send]], "and the send alone is a bar");
    }

    #[test]
    fn an_option_that_is_as_it_is_by_default_is_never_in_the_bar_and_always_a_menu_behind_the_overflow() {
        // Two options that are on their defaults, as Codex's Collaboration mode is on Default (Fast mode is not one of them any more: it is a
        // row of the menu of the model): nothing of them in the bar, and no width has them there.
        let mut items: Vec<Item> = five_settings().into_iter().filter(|item| !matches!(item.slot, Slot::Other(_))).collect();
        items.extend([Item { slot: Slot::Menu(0), width: 0.0 }, Item { slot: Slot::Menu(1), width: 0.0 }]);
        let of = |slot: Slot| items.iter().find(|item| item.slot == slot).unwrap().width;
        for pane in 140..1000 {
            let width = bar_in(pane as f32);
            let plan = plan(width, &items);
            let shown = plan.shown();
            assert_eq!(plan.behind.iter().filter(|slot| matches!(slot, Slot::Menu(_))).count(), 2, "both are behind the overflow at {pane}: {plan:?}");
            assert!(!shown.iter().any(|slot| matches!(slot, Slot::Menu(_))), "and neither is in the bar at {pane}: {plan:?}");
            assert!(shown.contains(&Slot::More), "the overflow is there for them at {pane}: {plan:?}");
            assert!(shown.contains(&Slot::Send) && shown.contains(&Slot::Model), "the send and the model at {pane}: {plan:?}");
            for row in &plan.rows {
                let used: f32 = row.iter().map(|&slot| if slot == Slot::Model { plan.model.unwrap_or(of(slot)) } else { of(slot) }).sum::<f32>() + GAP * (row.len() - 1) as f32;
                assert!(used <= width + 0.02, "a row of {used} in a bar of {width} at {pane}: {plan:?}");
            }
        }
        // Where there is room for all the rest, the overflow is what stands for them, between the mode and the ring, and nothing else is behind it.
        let wide = plan(bar_in(860.0), &items);
        assert_eq!(wide.rows, vec![vec![Slot::Attach, Slot::Model, Slot::Mode, Slot::More, Slot::Ring, Slot::Voice, Slot::Send]]);
        assert_eq!(wide.behind, vec![Slot::Menu(0), Slot::Menu(1)]);
        // An option that is shown and one that is not: the shown one is kept as before, the other is behind.
        let mut some = items.clone();
        some.push(Item { slot: Slot::Other(2), width: 60.0 });
        let plan = plan(bar_in(860.0), &some);
        assert_eq!(plan.behind, vec![Slot::Menu(0), Slot::Menu(1)]);
        assert!(plan.shown().contains(&Slot::Other(2)));
    }

    /// The controls of `five_settings` and `count` buttons of plugins, round like the `+`.
    fn with_plugins(count: usize) -> Vec<Item> {
        let mut items = five_settings();
        items.extend((0..count).map(|place| Item { slot: Slot::Plugin(place), width: HEIGHT }));
        items
    }

    #[test]
    fn a_button_of_a_plugin_stands_after_the_settings_before_the_overflow_and_the_ring() {
        let plan = plan(bar_in(860.0), &with_plugins(1));
        assert_eq!(plan.behind, vec![], "one more round button has room in 860 points");
        assert_eq!(
            plan.rows,
            vec![vec![Slot::Attach, Slot::Model, Slot::Mode, Slot::Other(0), Slot::Other(1), Slot::Plugin(0), Slot::Ring, Slot::Voice, Slot::Send]],
            "at the end of the left"
        );
        let mut slots = vec![Slot::Ring, Slot::Plugin(1), Slot::More, Slot::Other(5), Slot::Plugin(0), Slot::Mode];
        slots.sort();
        assert_eq!(
            slots,
            vec![Slot::Mode, Slot::Other(5), Slot::Plugin(0), Slot::Plugin(1), Slot::More, Slot::Ring],
            "the settings, then the buttons of plugins in their own order, then the overflow that stands for what is behind it"
        );
    }

    #[test]
    fn the_buttons_of_plugins_are_the_last_to_be_kept_and_go_behind_the_overflow_before_anything_the_bar_had() {
        // Mended to the new fact (the buttons are 24 and were 28, so a bar of 764 holds the settings and TWO buttons of plugins, 742, where it held one): 730 points of bar (a pane of 778) hold the
        // bar and the overflow (714) and not a button beside them (742): both are behind the overflow, and the bar has all it had.
        assert_eq!(plan(bar_in(860.0), &with_plugins(2)).behind, vec![], "a pane of 860 has room for the two");
        let two = plan(bar_in(778.0), &with_plugins(2));
        assert_eq!(two.behind, vec![Slot::Plugin(0), Slot::Plugin(1)]);
        assert_eq!(two.rows, vec![vec![Slot::Attach, Slot::Model, Slot::Mode, Slot::Other(0), Slot::Other(1), Slot::More, Slot::Ring, Slot::Voice, Slot::Send]]);
        // At every width a button of a plugin stands only where nothing but buttons of plugins is behind the overflow, and the buttons
        // that stand are the first of them.
        let items = with_plugins(3);
        for pane in 140..1000 {
            let plan = plan(bar_in(pane as f32), &items);
            let standing: Vec<Slot> = plan.shown().into_iter().filter(|slot| matches!(slot, Slot::Plugin(_))).collect();
            if !standing.is_empty() {
                assert!(plan.behind.iter().all(|slot| matches!(slot, Slot::Plugin(_))), "a button of a plugin stands while something else is behind the overflow, at {pane}: {plan:?}");
            }
            let want: Vec<Slot> = (0..standing.len()).map(Slot::Plugin).collect();
            assert_eq!(standing, want, "the buttons that stand are the first of them, at {pane}");
        }
    }

    #[test]
    fn with_buttons_of_plugins_the_controls_of_the_bar_leave_in_the_same_order_and_none_stays_that_would_not_without_them() {
        let (plain, with) = (five_settings(), with_plugins(2));
        let had = |plan: &Plan| -> Vec<Slot> { plan.shown().into_iter().filter(|slot| !matches!(slot, Slot::More | Slot::Plugin(_))).collect() };
        let order = [Slot::Send, Slot::Model, Slot::Attach, Slot::Mode, Slot::Voice, Slot::Ring, Slot::Other(0), Slot::Other(1)];
        for pane in 140..1000 {
            let (without, held) = (had(&plan(bar_in(pane as f32), &plain)), had(&plan(bar_in(pane as f32), &with)));
            for slot in &held {
                assert!(without.contains(slot), "{slot:?} stands beside buttons of plugins and not without them, at {pane}");
            }
            let kept: Vec<Slot> = order.iter().copied().filter(|slot| held.contains(slot)).collect();
            assert_eq!(kept, order[..kept.len()].to_vec(), "what stands is the first of the order of keeping, with the buttons of plugins as well, at {pane}");
        }
    }

    #[test]
    fn a_button_behind_the_overflow_costs_the_room_of_the_overflow_so_the_last_setting_goes_too_where_the_bar_was_just_wide_enough() {
        // The five settings, the ring, the voice and the send are 686 wide in all (702 when the buttons were 28): nothing is behind the overflow, and so there is none.
        assert_eq!(plan(686.0, &five_settings()).behind, vec![]);
        // With a button of a plugin that has no room, the overflow is needed, and it takes the room of the last setting: that is as
        // much as a button costs the bar, between 686 and 714 points of it, and the order in which the others leave does not change.
        let plan = plan(686.0, &with_plugins(1));
        assert_eq!(plan.behind, vec![Slot::Other(1), Slot::Plugin(0)]);
        assert!(plan.shown().contains(&Slot::More));
        // A bar that has room for the button has room for the whole of it: 686 and the button and its gap.
        assert_eq!(super::plan(714.0, &with_plugins(1)).behind, vec![]);
    }

    /// How wide the chip of how much is left is: `55% left` in 11 points, and the padding of a chip.
    const LEFT: f32 = 60.0;

    /// What a thread of Claude Code has in its bar: the `+`, the model, the mode, the ring, the voice and the send, and no other setting.
    fn claude_bar() -> Vec<Item> {
        five_settings().into_iter().filter(|item| !matches!(item.slot, Slot::Other(_))).collect()
    }

    /// `items` and the chip of how much is left.
    fn and_left(mut items: Vec<Item>) -> Vec<Item> {
        items.push(Item { slot: Slot::Left, width: LEFT });
        items
    }

    #[test]
    fn the_chip_of_what_is_left_stands_after_the_model_and_before_the_mode() {
        let plan = plan(bar_in(860.0), &and_left(claude_bar()));
        assert_eq!(plan.behind, vec![]);
        assert_eq!(plan.rows, vec![vec![Slot::Attach, Slot::Model, Slot::Left, Slot::Mode, Slot::Ring, Slot::Voice, Slot::Send]]);
        let mut slots = vec![Slot::Mode, Slot::Left, Slot::Attach, Slot::Model, Slot::Other(0)];
        slots.sort();
        assert_eq!(slots, vec![Slot::Attach, Slot::Model, Slot::Left, Slot::Mode, Slot::Other(0)], "the order of the type is the order of the bar");
    }

    #[test]
    fn the_chip_of_what_is_left_is_the_first_to_go_and_has_the_room_that_is_over_and_no_more() {
        let items = and_left(claude_bar());
        // The bar that holds all the rest and not a point more has no chip, and no overflow for it.
        let rest: f32 = claude_bar().iter().filter(|item| item.slot != Slot::More).map(|item| item.width).sum::<f32>() + GAP * 5.0;
        let tight = plan(rest, &items);
        assert!(!tight.shown().contains(&Slot::Left), "no room for it: {tight:?}");
        assert_eq!(tight.behind, vec![], "and it is not behind the overflow: it is not listed anywhere");
        assert!(!tight.shown().contains(&Slot::More), "so there is no overflow that would open an empty list: {tight:?}");
        assert_eq!(tight.shown(), plan(rest, &claude_bar()).shown(), "the rest is what it was without the chip");
        // With its own width and the gap before it, it stands, and not a point sooner.
        assert!(!plan(rest + GAP + LEFT - 1.0, &items).shown().contains(&Slot::Left));
        assert!(plan(rest + GAP + LEFT, &items).shown().contains(&Slot::Left));
        // Where the mode and the voice have to go behind the overflow, it is long gone.
        let narrow = plan(bar_in(360.0), &items);
        assert!(!narrow.shown().contains(&Slot::Left), "{narrow:?}");
        assert!(!narrow.behind.contains(&Slot::Left), "{narrow:?}");
    }

    #[test]
    fn the_chip_never_takes_the_room_of_a_control_the_bar_had_without_it_at_any_width() {
        // Whatever the bar holds, the chip makes no difference to what else stands, what is behind the overflow, or how wide the model is:
        // the plan without it is the plan with it, less the chip.
        for (what, plain) in [("five settings", five_settings()), ("Claude Code", claude_bar()), ("two plugins", with_plugins(2))] {
            let items = and_left(plain.clone());
            let mut stood = false;
            for pane in 140..1000 {
                let (with, without) = (plan(bar_in(pane as f32), &items), plan(bar_in(pane as f32), &plain));
                assert_eq!(with.behind, without.behind, "{what} at {pane}: the chip is in no list, and it makes no other control go");
                assert_eq!(with.model, without.model, "{what} at {pane}: the model is as wide as it was");
                let rows: Vec<Vec<Slot>> = with.rows.iter().map(|row| row.iter().copied().filter(|slot| *slot != Slot::Left).collect()).collect();
                assert_eq!(rows, without.rows, "{what} at {pane}: the rest stands where it stood");
                // Where it stands, nothing is behind the overflow for want of room, and it stands once the room is there, for good.
                let here = with.shown().contains(&Slot::Left);
                if here {
                    assert_eq!(with.rows.len(), 1, "{what} at {pane}: not in the second row of a bar that has no room");
                    assert!(with.behind.iter().all(|slot| matches!(slot, Slot::Menu(_))), "{what} at {pane}: something stood behind the overflow before the chip");
                }
                assert!(!stood || here, "{what} at {pane}: the chip stood in a bar that was narrower, and a wider one has no room for it");
                stood |= here;
            }
        }
    }

    #[test]
    fn the_chip_does_not_make_the_last_setting_go_where_the_bar_was_just_wide_enough_for_all_of_them() {
        // 686 points (702 with the buttons of 28) hold the five settings, the ring, the voice and the send and nothing more, so there is no overflow; the chip is
        // not a reason for one.
        let plan = plan(686.0, &and_left(five_settings()));
        assert_eq!(plan.behind, vec![]);
        assert!(!plan.shown().contains(&Slot::More) && !plan.shown().contains(&Slot::Left), "{plan:?}");
        assert!(plan.shown().contains(&Slot::Other(1)), "the last setting is where it was: {plan:?}");
        // The second row is the model alone and the overflow and the send: no chip there either.
        let two = super::plan(bar_in(150.0), &and_left(claude_bar()));
        assert_eq!(two.rows, vec![vec![Slot::Model], vec![Slot::More, Slot::Send]]);
    }

    #[test]
    fn the_bar_at_rest_has_four_things_and_needs_no_overflow_in_a_pane_where_the_old_bar_sent_most_of_its_things_behind_one() {
        // `build16_form_calm`: the gear of omp's settings left the bar for the menu of the model, and with it the mode and every option that is
        // as the agent usually has it (`calm::plan`), so a bar at rest is the plus, the model, the voice and the send. The room of 360 points
        // (a narrow pane) held four of the nine things of `five_settings` and put five behind the overflow; it holds all four of these.
        let rest: Vec<Item> = [(Slot::Attach, HEIGHT), (Slot::Model, 200.0), (Slot::Voice, HEIGHT), (Slot::Send, HEIGHT)]
            .into_iter()
            .map(|(slot, width)| Item { slot, width })
            .collect();
        for pane in [360.0, 400.0, 520.0, 860.0] {
            let rested = plan(bar_in(pane), &rest);
            assert_eq!(rested.behind, vec![], "{pane} points hold the four things of a bar at rest with nothing behind an overflow: {rested:?}");
            assert_eq!(rested.shown(), vec![Slot::Attach, Slot::Model, Slot::Voice, Slot::Send], "{pane}");
        }
        assert_eq!(plan(bar_in(360.0), &five_settings()).behind.len(), 5, "the old bar of a pane of this width: five things behind the overflow");
    }

    /// The foot line of an access chip (120), the chain (90), the overflow and, where it is asked for, the chip of the place the Thread runs at (80). The line has no send, so the
    /// plan holds no room and no gap for one (`plan_core`): the three chips and the two gaps between them are all the place needs, 298 points.
    fn foot_items(place: bool) -> Vec<Item> {
        let mut items = vec![Item { slot: Slot::Mode, width: 120.0 }, Item { slot: Slot::Where, width: 90.0 }, Item { slot: Slot::More, width: field::FOOT_CHIP }];
        if place {
            items.push(Item { slot: Slot::Place, width: 80.0 });
        }
        items
    }

    #[test]
    fn a_foot_line_holds_no_room_and_no_gap_for_a_send_that_it_has_none_of() {
        // The access chip, the chain and the place are 290 points and the two gaps between them 8: 298, and nothing is held after them for the send that only the card has.
        let line = plan(298.0, &foot_items(true));
        assert_eq!(line.shown(), vec![Slot::Where, Slot::Place, Slot::Mode], "the three chips and their two gaps are all that it needs: {line:?}");
        for width in 100..700 {
            let line = plan(width as f32, &foot_items(true));
            assert!(!line.shown().contains(&Slot::Send), "at {width} the plan names no send for a line that has none: {line:?}");
        }
    }

    #[test]
    fn the_chip_of_the_place_stands_after_the_chain_where_the_room_holds_it_whole_and_is_drawn_nowhere_else() {
        let with = plan(298.0, &foot_items(true));
        assert_eq!(with.rows, vec![vec![Slot::Where, Slot::Place, Slot::Mode]], "it stands after the chain in the order of the bar: {with:?}");
        assert_eq!(with.chain, None, "and the chain is whole beside it: {with:?}");
        let short = plan(297.0, &foot_items(true));
        assert!(!short.shown().contains(&Slot::Place) && !short.behind.contains(&Slot::Place), "a point short it is not drawn, and it is no row of the overflow either: {short:?}");
        assert_eq!(short.chain, None, "and the chain did not give up a letter for it: {short:?}");
        // The chip is never the reason that another control goes or that the chain is cut: where it stands the rest stands as it did without it, at every width.
        for width in 100..700 {
            let (with, without) = (plan(width as f32, &foot_items(true)), plan(width as f32, &foot_items(false)));
            let rows: Vec<Vec<Slot>> = with.rows.iter().map(|row| row.iter().copied().filter(|slot| *slot != Slot::Place).collect()).collect();
            assert_eq!(rows, without.rows, "at {width} the rest stands where it stood");
            assert_eq!((with.behind, with.chain, with.model), (without.behind, without.chain, without.model), "at {width} nothing else is left out, cut or shortened for it");
        }
    }

    #[test]
    fn the_chip_of_the_place_stands_after_the_isolation_in_the_foot_line_and_gives_way_to_it() {
        let mut slots = vec![Slot::Place, Slot::Isolation, Slot::Where, Slot::Mode];
        slots.sort();
        assert_eq!(slots, vec![Slot::Where, Slot::Isolation, Slot::Place, Slot::Mode], "the order of the type is the order of the bar");
        slots.sort_by_key(|slot| slot.foot_order());
        assert_eq!(slots, vec![Slot::Mode, Slot::Where, Slot::Isolation, Slot::Place], "the access, the chain, where the work will run, and the place it runs at");
        // Room for the chip of the isolation (60) and not for the place after it: the place is not drawn, the isolation is.
        let mut items = foot_items(true);
        items.push(Item { slot: Slot::Isolation, width: 60.0 });
        let room = plan(298.0 + 64.0 - 1.0, &items);
        assert!(room.shown().contains(&Slot::Isolation) && !room.shown().contains(&Slot::Place), "{room:?}");
        let both = plan(298.0 + 64.0, &items);
        assert!(both.shown().contains(&Slot::Isolation) && both.shown().contains(&Slot::Place), "{both:?}");
        // Where the isolation is a menu behind the overflow, the place is not drawn and is not in that list either.
        let tight = plan(298.0 - 40.0, &items);
        assert!(!tight.shown().contains(&Slot::Place) && !tight.behind.contains(&Slot::Place), "{tight:?}");
    }

    #[test]
    fn the_access_chip_does_not_give_up_its_words_to_make_room_for_the_place() {
        // At 250 points the place does not fit beside the access chip whole (it would at 210 beside its picture alone); that is no reason to make the access say less.
        let items = foot_items(true);
        assert!(!plan(250.0, &items).shown().contains(&Slot::Place));
        assert!(!compact_helps(250.0, &items, 28.0, None), "the picture alone would bring in the place and nothing else, which is no gain of a control");
    }

    /// `foot_items(true)` with the chips of what the Thread was given after the place: the tools (60 wide), and what was allowed (70) where `count` is two.
    fn given_items(count: usize) -> Vec<Item> {
        let mut items = foot_items(true);
        items.extend([60.0, 70.0].into_iter().take(count).enumerate().map(|(place, width)| Item { slot: Slot::Given(place), width }));
        items
    }

    #[test]
    fn the_chips_of_what_the_thread_was_given_stand_after_the_place_in_the_bar_and_in_the_foot_line() {
        let mut slots = vec![Slot::Given(1), Slot::Place, Slot::Given(0), Slot::Isolation, Slot::Where, Slot::Mode];
        slots.sort();
        assert_eq!(slots, vec![Slot::Where, Slot::Isolation, Slot::Place, Slot::Given(0), Slot::Given(1), Slot::Mode], "the order of the type is the order of the bar");
        slots.sort_by_key(|slot| slot.foot_order());
        assert_eq!(
            slots,
            vec![Slot::Mode, Slot::Where, Slot::Isolation, Slot::Place, Slot::Given(0), Slot::Given(1)],
            "the access, the chain, where the work will run, the place it runs at, and what the Thread was given"
        );
    }

    #[test]
    fn a_chip_of_what_the_thread_was_given_stands_where_the_room_holds_it_whole_and_is_a_row_of_the_overflow_where_it_does_not() {
        // The access chip (120), the chain (90) and the place (80) with the two gaps between them are 298 points, and the tools (60) with the gap before them 64 more.
        let items = given_items(1);
        let whole = plan(362.0, &items);
        assert_eq!(whole.rows, vec![vec![Slot::Where, Slot::Place, Slot::Given(0), Slot::Mode]], "it stands after the place in the order of the bar: {whole:?}");
        assert_eq!(whole.behind, vec![], "{whole:?}");
        // A point short it is a row of the list, and the dots stand for it; the place and the chain are as they were.
        let short = plan(361.0, &items);
        assert_eq!(short.rows, vec![vec![Slot::Where, Slot::Place, Slot::Mode, Slot::More]], "{short:?}");
        assert_eq!((short.behind.clone(), short.chain), (vec![Slot::Given(0)], None), "{short:?}");
        // At no width is it lost: it stands in the row or it is a row of the list.
        for width in 100..700 {
            let line = plan(width as f32, &items);
            assert!(line.shown().contains(&Slot::Given(0)) != line.behind.contains(&Slot::Given(0)), "at {width} it stands or it is a row of the list: {line:?}");
            assert!(!line.shown().contains(&Slot::Send), "at {width} the plan names no send for a line that has none: {line:?}");
        }
    }

    #[test]
    fn the_chips_of_what_the_thread_was_given_each_keep_their_place_and_the_first_that_has_no_room_is_the_first_row_of_the_list() {
        let items = given_items(2);
        // The tools (60) and what was allowed (70), each with the gap before it, after the 298 points of the others: 436.
        let both = plan(436.0, &items);
        assert_eq!(both.rows, vec![vec![Slot::Where, Slot::Place, Slot::Given(0), Slot::Given(1), Slot::Mode]], "{both:?}");
        let one = plan(435.0, &items);
        assert_eq!(one.rows, vec![vec![Slot::Where, Slot::Place, Slot::Given(0), Slot::Mode, Slot::More]], "the tools keep their place: {one:?}");
        assert_eq!(one.behind, vec![Slot::Given(1)], "and what was allowed is a row of the list: {one:?}");
        let none = plan(361.0, &items);
        assert_eq!(none.behind, vec![Slot::Given(0), Slot::Given(1)], "neither has room, and the rows of the list are in the order of the chips: {none:?}");
    }

    #[test]
    fn a_chip_that_stood_is_a_row_of_the_overflow_when_the_dots_that_a_chip_after_it_needs_take_its_room() {
        // 290 points hold the isolation beside the chain and the access chip and neither the place nor the tools after it. The tools are a row of the list, and its dots take the room that
        // the isolation had: it is a row of the list too, and the chain is whole.
        let mut items = given_items(1);
        items.push(Item { slot: Slot::Isolation, width: 60.0 });
        let line = plan(290.0, &items);
        assert_eq!(line.rows, vec![vec![Slot::Where, Slot::Mode, Slot::More]], "{line:?}");
        assert_eq!(line.behind, vec![Slot::Isolation, Slot::Given(0)], "{line:?}");
        assert_eq!(line.chain, None, "{line:?}");
    }
}
