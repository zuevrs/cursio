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
//! The controls, then (the owner's A910, way C, build305; and the foot line under the card is gone, the owner's A1395): the CARD's row, each control 24 high and 4 from the next, the whole
//! row 8 in from the sides and the bottom of the card: the `+` at the left, the mode and the model's chip, the ring of the context, the voice and the Send (or Stop) at the right, where the
//! eye ends. The model is in the card, in the row of the words, and it says less before the words of the field have less than `field::TEXT_LEAST`, or than the line that is written needs: the mode says its picture alone
//! first, then the model the bars of how much it thinks, then its name by the room that is left, then its mark alone (`Form`, `one_row`, `one_row_for`, `stacked_forms`); never the stacked card for one line of words. A setting that is not
//! the usual, what the Thread was given and a button of a plugin are controls of the stacked card's row, which the card is where one of them stands; where they do not all fit what does not
//! goes behind the overflow, which opens the same menus as a list, and the order in which the controls are kept is the order in which they are missed least last (`Slot::keeping`). Nothing in
//! the row wraps and nothing is made smaller to fit.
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
#[cfg(test)]
mod cut_chip_tests;
#[cfg(test)]
mod wave_tests;
#[cfg(test)]
mod screen_tests;
#[cfg(test)]
mod list_tests;

/// How high every control of the bar is (the card's `field::CONTROLS`, the Send button's too), and the room between one and the next.
pub(super) const HEIGHT: f32 = field::CONTROLS;
pub(super) const GAP: f32 = S1;
/// How big the ring of the context is: its stroke is part of this. The button that holds it is as high as the controls beside it (`HEIGHT`), so a ring that is
/// smaller than the chips beside it (the owner's A933f: «иконка контекстного окна кажется большой») moves nothing around it.
pub(super) const RING: f32 = 14.0;
/// How wide the overflow is: round, as high as the bar.
pub(super) const MORE: f32 = HEIGHT;
/// The least that the chip of the model is cut to where the room is short: its disc and the start and the end of its name, with an
/// ellipsis between them. A bar that cannot give it this much has a second row.
pub(super) const MODEL_LEAST: f32 = 96.0;
/// What a width is let go over by, so that a sum of fractions that comes to the width does not tip a control out of its row.
const EPS: f32 = 0.01;
/// How wide the bar of the card is at least for all of its controls to stand in ONE row with the model's chip as its mark alone: the `+`, the model, the voice and the send,
/// each 24 and 4 from the next. Under it (a pane under about 150 points, which gives up) the bar is planned as it always was, with an overflow.
pub(super) const STACK_LEAST: f32 = 4.0 * HEIGHT + 3.0 * GAP;
/// Where what the Thread was given begins in the order of keeping: after any setting that an agent has (a place is a handful at most).
const GIVEN_FROM: usize = 32;
/// Where the buttons of plugins begin in the order of keeping: after what the Thread was given.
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
    /// A chip of what the Thread was given, by its place among those chips (`strip::Stands::FootRow`): what was allowed for the session and the words of what is off, in the
    /// order of `strip::strip_items`. (The Cursio tools are no chip: they are rows of the `+` list.) It stands after the settings, and where there is no room for it it is a row of the overflow's list: what the Thread was given is never left unsaid for want of
    /// room. (At the end of the list: the order of the bar is `bar_order`.)
    Given(usize),
    /// The wave: the button that begins a spoken conversation with the agent of this Thread (`ChatView::wave_button`). It stands against the voice, before it, is one of the controls of the
    /// row like the voice, and where the bar has no room for it it is a row of the overflow's list, "Talk with ...". (At the end of the list: the order of the bar is `bar_order`.)
    Wave,
    /// The screen button: it begins showing a window or the whole screen to the agent of this Thread, on the person's yes (`ChatView::screen_entry`). It stands against the voice, after the wave, is one
    /// of the controls of the row like them, and where the bar has no room for it it is the rows of the overflow's list that make the same choice. (At the end of the list: the order of the bar is
    /// `bar_order`.)
    Screen,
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
    /// Where it stands in the bar from left to right: the `+`, what the agent is set to (the plan that is left, how freely it acts, the other settings, what the Thread was given, the
    /// buttons of plugins), the overflow, and at the right the model with the ring of the context, the voice and the send. The mode stands before the model, as the picker of the mode
    /// stands before the picker of the model in Cursor's field.
    fn bar_order(self) -> (u8, usize) {
        match self {
            Slot::Attach => (0, 0),
            Slot::Text => (0, 1),
            Slot::Left => (1, 0),
            Slot::Mode => (2, 0),
            Slot::Other(place) => (3, place),
            Slot::Given(place) => (4, place),
            Slot::Plugin(place) => (5, place),
            Slot::More => (6, 0),
            Slot::Model => (7, 0),
            Slot::Ring => (8, 0),
            Slot::Wave => (8, 1),
            Slot::Screen => (8, 2),
            Slot::Voice => (9, 0),
            Slot::Send => (10, 0),
            Slot::Menu(place) => (11, place),
        }
    }

    /// Whether it stands at the right of the bar, against the send, and not at the left, after the `+`: the model with its mark and how much it thinks, the ring, the voice
    /// and the send (the owner's A910: the model is in the card's row, at the right of the words, and at the right of the stacked card's bottom row).
    fn right(self) -> bool {
        matches!(self, Slot::Model | Slot::Ring | Slot::Wave | Slot::Screen | Slot::Voice | Slot::Send)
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
            // Never kept by this order: it has what is over, and no more (see `plan`).
            Slot::Left => usize::MAX / 4,
            Slot::Attach => 2,
            Slot::Mode => 3,
            Slot::Voice => 4,
            // Kept with the voice and after it (the bar hands it in after the voice, and the order of equals is the order it is handed in): a person who reaches for the one reaches for the other, and
            // both are kept before a setting that is read and not changed.
            Slot::Wave => 4,
            // Kept with the two and after them: the three are the buttons for the agent's ear and eye, and a person who has the room for one has it for the others.
            Slot::Screen => 4,
            Slot::Ring => 5,
            Slot::Other(place) => 6 + place,
            Slot::Given(place) => GIVEN_FROM + place,
            // Never in the bar: where it would be kept makes no difference.
            Slot::Menu(place) => usize::MAX / 2 + place,
            Slot::Plugin(place) => PLUGINS_LAST + place,
        }
    }
}

/// How the chip of the model is drawn in the card (the owner's A910): WHOLE (its mark, its name and how much it thinks), the MARK and the NAME only, or the MARK alone. The
/// card says less of the model before it gives the words less than `field::TEXT_LEAST`, and it is the chip that says less, never the stacked card for one line of words. The sign of how much
/// the model thinks goes first, then the name is cut by the room that is left (an ellipsis ends it, or stands in its middle where it is an id, down to `MODEL_LEAST`), and the mark alone is the last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Form {
    #[default]
    Whole,
    Name,
    Mark,
    /// The chip of a model whose name is longer than the short chip says it (`Short::full`), where the row has room for more of the name than the short chip has: the words keep
    /// their least and the chip takes the rest, up to the name whole, and the layout cuts what is beyond the room with an ellipsis (`Plan::model`), so a name is cut by the room
    /// that the row has and not by a count of letters.
    Full,
}

/// How wide the two shorter chips of the model are, in points: `name` (the mark and the name, without how much it thinks and without the caret of its menu) is none for a chip that has neither to give up, whose whole chip is that. `full` is how wide its chip is with the name whole, for a model
/// whose name is longer than its whole chip says it (`chat_options::ModelControl::chip_with_room`), and none for every other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Short {
    pub name: Option<f32>,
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
pub(super) fn plan_with_bare(width: f32, items: &[Item], bare: Option<f32>) -> Plan {
    let of = |slot: Slot| items.iter().find(|item| item.slot == slot).map(|item| item.width);
    let (send, model, more) = (of(Slot::Send), of(Slot::Model), of(Slot::More).unwrap_or(MORE));
    let bare = model.zip(bare).filter(|&(model, bare)| bare + EPS < model).map(|(_, bare)| bare);
    // The chip of what is left of the plan is not kept in the order of the others, for it has no place among them: it stands where the
    // bar has room for everything else and for it, and is not there where it has not, and neither stands behind the overflow nor makes
    // the overflow needed. So it never takes the room of a control that the bar had before it.
    let left = of(Slot::Left);
    let menus: Vec<Slot> = items.iter().map(|item| item.slot).filter(|slot| matches!(slot, Slot::Menu(_))).collect();
    let mut rest: Vec<Item> = items
        .iter()
        .filter(|item| !matches!(item.slot, Slot::Send | Slot::Model | Slot::More | Slot::Left | Slot::Menu(_)))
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
        return Plan { rows: vec![vec![Slot::Model], second], behind, model: cut, bare: without };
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
    Plan { rows: vec![in_order(shown)], behind, model: cut, bare: without }
}

/// How many controls a plan keeps in the bar: the overflow and the chip of the plan that is left are not counted, for they stand where the rest leave room.
fn kept_of(plan: &Plan) -> usize {
    plan.rows.concat().into_iter().filter(|slot| !matches!(slot, Slot::More | Slot::Left)).count()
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
/// leave them; and at the right the chip of how freely the agent acts, the chip of the model, the ring of the context, the voice and the send (the owner's A910, way C: the model is in the
/// card's row; his A1395: so are the mode and the ring), the last of them ending as far in from the
/// bar's room as the `+` begins (`field::SEND_INSET`, his A1037g), so that the round buttons at the two ends stand one distance from the card's two edges.
#[derive(Debug, PartialEq)]
pub(super) struct OneRow {
    /// The bar's own plan, one row of it: the `+` first where the bar has one (a Thread on another computer cannot attach), the mode, the model, the ring, the voice and the send; never the
    /// words, which stand between the `+` and the mode (`Bar::place_one_row`).
    pub plan: Plan,
    /// How wide the words' room is, the kit's padding at its sides included, in points.
    pub text: f32,
    /// Whether this is a row at all: the words have `field::TEXT_FLOOR` with the chips as short as they can be said, and nothing stands in the bar that the row has no place for.
    pub fits: bool,
    /// How the chip of the model is drawn in this row.
    pub form: Form,
    /// Whether the chip of the mode is drawn as its picture alone (`Entry::compact`).
    pub narrow: bool,
}

/// What the one row holds besides the `+`, the model, the voice and the send: how freely the agent acts and the ring of the context. A control that is not one of these (a setting that is
/// not the usual, what the Thread was given, a button of a plugin, a list that is only a menu) has no place in the one row: the card is the stacked card where one stands.
fn is_of_the_row(slot: Slot) -> bool {
    matches!(slot, Slot::Attach | Slot::Mode | Slot::Model | Slot::Ring | Slot::Wave | Slot::Screen | Slot::Voice | Slot::Send | Slot::More)
}

/// One rung of `Ladder`: what the mode's chip is and what the model's chip is, each with its width and none where the bar has none.
type Rung = (Option<(bool, f32)>, Option<(Form, f32)>);

/// The ways that the mode's chip and the model's chip say less, in the order in which they do it: the chip of the model stays whole while the chip of the mode gives up its words for its picture
/// (`compact`, where it has one), and then the model says its mark and its name only, and then its mark alone. Each is the width of the mode's chip (none where the bar has no mode) and the form of
/// the model's chip with its width (none where it has none).
type Ladder = Vec<Rung>;

/// The pairs of `Ladder` for a mode of `mode` points (whole) or `compact` (its picture alone), and the forms of the model's chip: `whole`, and what `short` says.
fn ladder(mode: Option<f32>, compact: Option<f32>, model: Option<f32>, short: Option<Short>) -> Ladder {
    let modes: Vec<Option<(bool, f32)>> = match mode {
        None => vec![None],
        Some(whole) => {
            let mut modes = vec![Some((false, whole))];
            modes.extend(compact.filter(|&compact| compact + EPS < whole).map(|compact| Some((true, compact))));
            modes
        }
    };
    let forms: Vec<Option<(Form, f32)>> = match model {
        None => vec![None],
        Some(whole) => {
            let mut forms = vec![(Form::Whole, whole)];
            if let Some(short) = short {
                if let Some(name) = short.name.filter(|&name| name + EPS < whole) {
                    forms.push((Form::Name, name));
                }
                let last = forms.last().map_or(whole, |form| form.1);
                if short.mark + EPS < last {
                    forms.push((Form::Mark, short.mark));
                }
            }
            forms.into_iter().map(Some).collect()
        }
    };
    let mut pairs: Ladder = modes.iter().map(|mode| (*mode, forms[0])).collect();
    let last = modes.last().copied().flatten();
    pairs.extend(forms[1..].iter().map(|form| (last, *form)));
    pairs
}

/// The one row for a bar `width` wide whose controls are `items` (the `+` among them, the words not), whose model's chip can also be said in `short`, and whose mode's chip in `compact`. The
/// chips are as WHOLE as they can be while the words keep `field::TEXT_LEAST` (`ladder`): where they would not, the mode says its picture alone, the model its mark and its name only, and
/// where they still would not, its name is cut by the room that is left (`MODEL_LEAST` at the least), and then it is its mark alone; and the row is the row (`fits`) wherever the words keep `field::TEXT_FLOOR` after that. Nothing of the row is ever put behind an overflow: the
/// `+`, the mode, the model, the ring, the voice and the send are always in it.
pub(super) fn one_row(width: f32, items: &[Item], short: Option<Short>, compact: Option<f32>) -> OneRow {
    one_row_for(width, items, short, compact, 0.0)
}

/// `one_row` for words that need `wanted` points of room to be one line (`field::room_for_line`): the chips say less for them, in the order of `ladder`, before the card is the stacked one for a
/// line that the row could hold, and the words keep at least `field::TEXT_LEAST` whatever they need. Where even the shortest chips leave them less than they need, the row is the one that those
/// chips make, and it is the line that does not fit it.
pub(super) fn one_row_for(width: f32, items: &[Item], short: Option<Short>, compact: Option<f32>, wanted: f32) -> OneRow {
    let least = wanted.max(field::TEXT_LEAST);
    let wide = |slot: Slot| items.iter().find(|item| item.slot == slot).map(|item| item.width);
    let lead = wide(Slot::Attach).map(|attach| field::PLUS_INSET + attach + GAP);
    // The last control of the row ends `field::SEND_INSET` in from the bar's room, as the `+` begins `field::PLUS_INSET` in from it (his A1037g): that much is not the words'. A row with nothing at
    // its right (no model, no voice, no send) has the words to the bar's edge.
    let tail = if [Slot::Mode, Slot::Model, Slot::Ring, Slot::Wave, Slot::Screen, Slot::Voice, Slot::Send].into_iter().any(|slot| wide(slot).is_some()) { field::SEND_INSET } else { 0.0 };
    // What is at the right of the model, each with the gap before it (the first is the gap between the words and it).
    let others: f32 = [Slot::Ring, Slot::Wave, Slot::Screen, Slot::Voice, Slot::Send].into_iter().filter_map(wide).map(|each| GAP + each).sum();
    let pairs = ladder(wide(Slot::Mode), compact, wide(Slot::Model), short);
    // What the words have where the mode's chip and the model's are these.
    let room = |pair: &Rung| {
        width - lead.unwrap_or(0.0) - tail - others - pair.0.map_or(0.0, |(_, each)| GAP + each) - pair.1.map_or(0.0, |(_, each)| GAP + each)
    };
    let mut chosen = pairs.iter().find(|pair| room(pair) + EPS >= least).or_else(|| pairs.last()).copied().unwrap_or((None, None));
    // Where the chip fits whole and the model has a longer name than it says, the name is said by the room that the words can spare (they keep their least), up to the name whole.
    let mut cut = None;
    if let (mode, Some((Form::Whole, whole))) = chosen {
        let spare = room(&(mode, None)) - GAP - least;
        if let Some((grown, needs_cut)) = grown(whole, short, spare) {
            chosen = (mode, Some((Form::Full, grown)));
            cut = needs_cut.then_some(grown);
        }
    }
    // Where the name does not fit whole with the words at their least, the mark alone is not the next thing the chip says: the name is cut by the room that is left and not given up (the chip ends it
    // with an ellipsis), for as long as the chip stays `MODEL_LEAST` wide, for a model is known by its name. A model that has no level to say has its whole chip for its name.
    if matches!(chosen.1, Some((Form::Mark, _)))
        && let Some(short) = short
        && let Some(whole) = wide(Slot::Model)
        && let Some(by_room) = cut_by(room(&(chosen.0, None)) - GAP - least, whole, short)
    {
        chosen = (chosen.0, Some(by_room));
        cut = Some(by_room.1);
    }
    let text = room(&chosen);
    let fits = text + EPS >= field::TEXT_FLOOR && items.iter().all(|item| is_of_the_row(item.slot));
    let mut row: Vec<Slot> = Vec::new();
    row.extend(lead.map(|_| Slot::Attach));
    row.extend(chosen.0.map(|_| Slot::Mode));
    row.extend(chosen.1.map(|_| Slot::Model));
    row.extend([Slot::Ring, Slot::Wave, Slot::Screen, Slot::Voice, Slot::Send].into_iter().filter(|slot| wide(*slot).is_some()));
    let plan = Plan { rows: vec![row], behind: Vec::new(), model: cut, bare: false };
    OneRow { plan, text, fits, form: chosen.1.map_or(Form::Whole, |(form, _)| form), narrow: chosen.0.is_some_and(|(compact, _)| compact) }
}

/// How wide the chip of the model is where it says its name whole instead of what the short chip says (`Form::Full`), and whether the layout has to cut the name to that width:
/// the chip that fits as it is takes the room that is left (`most`, the widest it may be), up to its name whole. None where the model has no longer name (`Short::full`), or the
/// room is no more than the chip has.
fn grown(whole: f32, short: Option<Short>, most: f32) -> Option<(f32, bool)> {
    let full = short?.full.filter(|&full| full > whole + EPS)?;
    (most > whole + EPS).then(|| (full.min(most), full > most + EPS))
}

/// Where the chip would be its mark alone and `spare` points are free beside it: the chip with its name cut by that room (its mark and its name where the model says a level, which the chip
/// leaves out, else its whole chip) and the room that it is cut to. None where the room is under what a name is known by (`MODEL_LEAST`), or holds the name as it is.
fn cut_by(spare: f32, whole: f32, short: Short) -> Option<(Form, f32)> {
    (spare + EPS >= MODEL_LEAST && spare + EPS < short.name.unwrap_or(whole)).then(|| (if short.name.is_some() { Form::Name } else { Form::Whole }, spare))
}

/// The bar of the STACKED card when every control of it stands in ONE row, the chips as whole as the room lets them be: the `+` and the mode at the left and the model, the ring, the voice and
/// the send at the right. None where the bar has a control that is not one of these (the planner of `plan_with_bare` has those), or where even the model's mark alone leaves one out (a bar
/// under `STACK_LEAST`, which is a pane that gives up). Whether the chip of the mode is its picture alone comes with it (`ladder`).
pub(super) fn stacked_forms(width: f32, items: &[Item], short: Option<Short>, compact: Option<f32>) -> Option<(Plan, Form, bool)> {
    if !items.iter().all(|item| is_of_the_row(item.slot)) {
        return None;
    }
    let wide = |slot: Slot| items.iter().find(|item| item.slot == slot).map(|item| item.width);
    let whole = wide(Slot::Model)?;
    let fixed: Vec<f32> = [Slot::Attach, Slot::Ring, Slot::Wave, Slot::Screen, Slot::Voice, Slot::Send].into_iter().filter_map(wide).collect();
    let pairs = ladder(wide(Slot::Mode), compact, Some(whole), short);
    let held = |pair: &Rung| {
        let chips: Vec<f32> = pair.0.iter().map(|(_, each)| *each).chain(pair.1.iter().map(|(_, each)| *each)).collect();
        fixed.iter().sum::<f32>() + chips.iter().sum::<f32>() + GAP * (fixed.len() + chips.len()).saturating_sub(1) as f32
    };
    let mut chosen = pairs.iter().find(|pair| held(pair) <= width + EPS).copied()?;
    // The same as in the one row: the chip that fits whole says a longer name by the room that is left, cut at it by the layout where the name is longer.
    let mut cut = None;
    if let (mode, Some((Form::Whole, each))) = chosen {
        let spare = width - held(&(mode, None)) - GAP;
        if let Some((grown, needs_cut)) = grown(each, short, spare) {
            chosen = (mode, Some((Form::Full, grown)));
            cut = needs_cut.then_some(grown);
        }
    }
    // And the name that does not fit is cut by the room beside the controls, as in the one row: the stacked card has the whole of this row for them, and the mark alone is not what it is left with.
    if matches!(chosen.1, Some((Form::Mark, _)))
        && let Some(short) = short
        && let Some(by_room) = cut_by(width - held(&(chosen.0, None)) - GAP, whole, short)
    {
        chosen = (chosen.0, Some(by_room));
        cut = Some(by_room.1);
    }
    let mut row: Vec<Slot> = Vec::new();
    row.extend(wide(Slot::Attach).map(|_| Slot::Attach));
    row.extend(chosen.0.map(|_| Slot::Mode));
    row.push(Slot::Model);
    row.extend([Slot::Ring, Slot::Wave, Slot::Screen, Slot::Voice, Slot::Send].into_iter().filter(|slot| wide(*slot).is_some()));
    let form = chosen.1.map_or(Form::Whole, |(form, _)| form);
    Some((Plan { rows: vec![row], behind: Vec::new(), model: cut, bare: false }, form, chosen.0.is_some_and(|(compact, _)| compact)))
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
    /// How wide the chip of the mode is as its picture alone (`one_row`), for a mode that has one.
    pub compact: Option<f32>,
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
                    && a.name.is_some() == b.name.is_some()
                    && a.name.zip(b.name).is_none_or(|(x, y)| near(x, y))
                    && a.full.is_some() == b.full.is_some()
                    && a.full.zip(b.full).is_none_or(|(x, y)| near(x, y))
            })
            && self.compact.is_some() == other.compact.is_some()
            && self.compact.zip(other.compact).is_none_or(|(a, b)| near(a, b))
            && self.items.len() == other.items.len()
            && self.items.iter().zip(&other.items).all(|(a, b)| a.slot == b.slot && near(a.width, b.width))
    }

    /// The bar of a card that no frame has drawn yet, in a bar `width` wide: the `+`, the voice and the send (the model's chip is measured by the first frame that draws it). The
    /// first frame is decided from it, and the next from what was drawn.
    pub(super) fn typical(width: f32) -> Measured {
        let items = [(Slot::Attach, HEIGHT), (Slot::Voice, HEIGHT), (Slot::Send, HEIGHT)].into_iter().map(|(slot, width)| Item { slot, width }).collect();
        Measured { width, items, bare: None, short: None, compact: None }
    }
}

/// Where the bar writes what it measured, for the card to read in the next frame.
pub(super) type Seen = Rc<RefCell<Option<Measured>>>;

// ---- the bar that is drawn -------------------------------------------------------------------------------------------------------

/// What is behind the overflow, as the bar last planned it: the menu of the overflow is made when it opens and lists what is behind it
/// then. The bar writes it in the frame that it is drawn, and the menu reads it.
pub(super) type Behind = Rc<RefCell<Vec<Slot>>>;

/// What a frame knows of the settings of the Thread (`ChatView::footer_frame`): what the rule of the bar is given, what it says is worth a chip, and the rows below the
/// second hairline of the model's menu. It is made once for the frame, and the card's bar and the box that edits a message read it.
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
    /// The same control without the word of how much it thinks and the caret of its menu, for the chip of the model (`plan_with_bare`): measured every frame and
    /// drawn in place of `element` only where the room is short.
    bare: Option<AnyElement>,
    /// The same control with its picture alone, for the chip of the access (`compact_helps`): drawn in place of `element` where that keeps more of the bar.
    compact: Option<AnyElement>,
    /// The chip of the model with its mark and its name only, and with its mark alone (`one_row`): drawn in place of `element` where the words of the field need the room.
    name: Option<AnyElement>,
    mark: Option<AnyElement>,
    /// The chip of a model whose name is longer than `element` says it, with the name whole (`Form::Full`): drawn in place of `element` where the row has room for more of the name.
    full: Option<AnyElement>,
    /// The chip of the model with its mark and its name alone, the name whole as the agent says it: drawn in place of `element` where the bar cuts the chip by the room that is left (`Plan::model`)
    /// and it is not the chip with the name whole (`full`), so that the layout cuts the name itself, and not one that a count of letters has cut already.
    cut: Option<AnyElement>,
}

impl Entry {
    pub(super) fn new(slot: Slot, element: AnyElement) -> Self {
        Entry { slot, element, listing: None, bare: None, compact: None, name: None, mark: None, full: None, cut: None }
    }

    /// What the chip of a model with a long name is made as where its row has room for the name (`Form::Full`): the same control with the same names and the same menu (they share
    /// their state), saying more of the name than `element` does.
    pub(super) fn with_room(mut self, element: Option<AnyElement>) -> Self {
        self.full = element;
        self
    }

    /// What the chip of the model is made as where the bar cuts it by the room that is left (`Plan::model`): the same control with the same names and the same menu, the name whole and nothing after it.
    pub(super) fn with_cut(mut self, element: AnyElement) -> Self {
        self.cut = Some(element);
        self
    }

    /// What the chip of the model is made as where the card gives the words the room (`one_row`): the mark with the name only (without the bars and the caret; none for a chip that has neither) and the
    /// mark alone. The same control with the same names and the same menu (they share their state), saying less.
    pub(super) fn shorter(mut self, name: Option<AnyElement>, mark: AnyElement) -> Self {
        self.name = name;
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
    /// How much room the words written in the field need to be one line (`field::room_for_line`), none where nothing is written: the chips of the one row say less for them (`one_row_for`).
    wanted: f32,
}

impl Bar {
    /// The bar of these controls, and the overflow that goes with it.
    pub(super) fn new(mut entries: Vec<Entry>, behind: Behind, seen: Seen, theme: Theme, cx: &mut Context<ChatView>) -> Self {
        let lists: Vec<(Slot, Listing)> = entries.iter().filter_map(|entry| entry.listing.clone().map(|rows| (entry.slot, rows))).collect();
        entries.push(Entry::new(Slot::More, more_button(theme, more_menu(behind.clone(), lists), cx)));
        entries.sort_by_key(|entry| entry.slot);
        let one_row = entries.iter().any(|entry| entry.slot == Slot::Text);
        Bar { entries, behind, seen, one_row, wanted: 0.0 }
    }

    /// The bar for words that need `room` points to be one line: the card decided its shape by the same number (`ChatView::settle_shape`), so the bar plans the chips by it too.
    pub(super) fn wanting(mut self, room: f32) -> Self {
        self.wanted = room;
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
        let one_row = self.one_row;
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.flex_shrink = 0.0;
        let layout = window.request_measured_layout(style, move |known, available, _, _| {
            let width = known.width.or(match available.width {
                AvailableSpace::Definite(width) => Some(width),
                AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
            });
            let count = width.map_or(1, |width| card_rows(crate::scale::design(f32::from(width)), model));
            // The one row is as high as the card; its controls are 24 in it, centred, and the text is as high as the row.
            let high = if one_row { field::ONE_ROW } else { height(count) };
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
        // The chip of the model also says less: the mark with the name, and the mark alone (`one_row`).
        let short = at(Slot::Model).and_then(|ix| {
            let entry = &mut self.entries[ix];
            let mark = entry.mark.as_mut().map(|mark| f32::from(mark.layout_as_root(natural, window, cx).width) / factor)?;
            let name = entry.name.as_mut().map(|name| f32::from(name.layout_as_root(natural, window, cx).width) / factor);
            let full = entry.full.as_mut().map(|full| f32::from(full.layout_as_root(natural, window, cx).width) / factor);
            Some(Short { name, mark, full })
        });
        let compact = at(Slot::Mode)
            .and_then(|ix| self.entries[ix].compact.as_mut())
            .map(|compact| f32::from(compact.layout_as_root(natural, window, cx).width) / factor);
        let width = f32::from(bounds.size.width) / factor;
        // The one row and the stacked card that has only the controls of the row plan the chip of the mode and the chip of the model together (`one_row`, `stacked_forms`): the mode says its
        // picture alone first, and then the model says less. The bar that has an overflow says the mode's picture alone where that keeps more of its controls (`compact_helps`).
        let mut form = Form::Whole;
        let narrow;
        let plan = if self.one_row {
            let row = one_row_for(width, &items, short, compact, self.wanted);
            (form, narrow) = (row.form, row.narrow);
            row.plan
        } else if let Some((plan, chosen, small)) = stacked_forms(width, &items, short, compact) {
            (form, narrow) = (chosen, small);
            plan
        } else {
            let small = compact.filter(|&compact| compact_helps(width, &items, compact, bare));
            narrow = small.is_some();
            let planned: Vec<Item> = match small {
                Some(compact) => items.iter().map(|item| if item.slot == Slot::Mode { Item { slot: item.slot, width: compact } } else { *item }).collect(),
                None => items.clone(),
            };
            plan_with_bare(width, &planned, bare)
        };
        *self.behind.borrow_mut() = plan.behind.clone();
        self.remember(Measured { width, items: items.clone(), bare, short, compact }, window);
        // The chip of the model that says less where the words of the field need the room, or more of its name where the row has room for it (`one_row`, `stacked_forms`).
        if form != Form::Whole
            && let Some(ix) = at(Slot::Model)
        {
            let shorter = match form {
                Form::Name => self.entries[ix].name.take(),
                Form::Full => self.entries[ix].full.take(),
                _ => self.entries[ix].mark.take(),
            };
            if let Some(shorter) = shorter {
                self.entries[ix].element = shorter;
                sizes[ix] = self.entries[ix].element.layout_as_root(natural, window, cx);
            }
        }
        if narrow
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
        // A model that is still wider than its row is made as wide as the row, and says less of its name: the name alone, cut by the layout (in its middle where it is an id, `chat_options::cut_in_middle`). (The chip with the name whole, `Form::Full`, is
        // cut by the layout as it is.)
        if let (Some(cut), Some(ix)) = (plan.model, at(Slot::Model)) {
            if form != Form::Full
                && let Some(name) = self.entries[ix].cut.take()
            {
                self.entries[ix].element = name;
            }
            let room = size(AvailableSpace::Definite(gpui_kit::px(cut * factor)), AvailableSpace::MaxContent);
            sizes[ix] = self.entries[ix].element.layout_as_root(room, window, cx);
        }
        if self.one_row {
            return self.place_one_row(&plan, bounds, &mut sizes, &slots, window, cx);
        }
        let gap = gpui_kit::px(GAP * factor);
        let row_height = gpui_kit::px(crate::scale::lens(HEIGHT));
        let row_gap = gpui_kit::px(crate::scale::lens(GAP));
        for (number, row) in plan.rows.iter().enumerate() {
            let mut row = row.clone();
            // A slot that the plan names and no control stands for takes no room and no gap.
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
            for &slot in row.iter().filter(|slot| !slot.right()) {
                let width = at(slot).map_or(gpui_kit::px(0.0), |ix| sizes[ix].width);
                put(slot, x, window, cx);
                x += width + gap;
            }
            let mut end = bounds.origin.x + bounds.size.width;
            let mut right = Vec::new();
            for &slot in row.iter().rev().filter(|slot| slot.right()) {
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
/// How far from the edge of the window the library keeps a popup, in real points (it does not say it, so it is written here again). A popup that is wider or taller than the window less this
/// on both sides is put against the near edge and left to run out of the far one, and a row that runs out is a row that cannot be reached.
const POPUP_EDGE: f32 = 8.0;
/// The least that the list is cut to, however small the window: a window that has less room than this has no room for a list, and is none that the app opens (its least is 560 by 360 points).
const LIST_FLOOR: f32 = 120.0;

/// How wide the list behind the overflow is at least and at most, and how high it is before it scrolls, in a window `across` wide and `down` high (design points). Where the window has room
/// they are the numbers above and nothing changes; where it has less (a short window at the largest interface size, a window that a layout squeezed) the list is cut to the room that is there, so that
/// the end of a row and the last row stand inside the window and not past its edge.
fn list_limits(across: f32, down: f32) -> (f32, f32, f32) {
    let edge = crate::scale::design(POPUP_EDGE);
    let room = |side: f32| (side - 2.0 * edge).max(LIST_FLOOR);
    (LIST_LEAST.min(room(across)), LIST_MOST.min(room(across)), LIST_HIGH.min(room(down)))
}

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
        // Each menu sets its own size; the list is as wide as the widest of them and scrolls where it is tall, and is never wider or taller than the window it opens in has room for.
        let window_size = crate::scale::viewport(window);
        let (least, most, high) = list_limits(f32::from(window_size.width), f32::from(window_size.height));
        menu.min_w(px(least)).max_w(px(most)).max_h(px(high)).scrollable(true)
    }
}

/// The overflow: three dots on a round button as high as the bar, that opens the list upward over itself. It is not there while the
/// controls all fit (the bar does not place it), and it is the only control that the bar adds to what the window makes.
fn more_button(theme: Theme, menu: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static, cx: &mut Context<ChatView>) -> AnyElement {
    let look = ButtonCustomVariant::new(cx)
        .color(transparent_black())
        .foreground(theme.text_dim)
        .hover(design::hover(&theme, Tone::Raised))
        .active(design::pressed(&theme, Tone::Raised));
    // Made as the round buttons of `widgets::round_button` are, which cannot open a menu: the library draws the picture at three quarters
    // of the size it is given, so this makes it half of the button.
    let size = MORE;
    let button = Button::new("chat-more-menu")
        .custom(look)
        .icon(Icon::empty().path(assets::MORE))
        .with_size(Size::Size(px(size * 2.0 / 3.0)))
        .shaped(crate::design::Form::Press)
        .size(px(size))
        .p_0()
        .cursor_pointer()
        .tab_stop(true)
        .key_context(crate::controls::stop_context("chat-more"));
    // Its tooltip is not drawn over the list it opens: the list says what the dots are (`widgets::TipGate`).
    let wrapper = widgets::list_button("chat-more", button, Anchor::BottomLeft, menu, widgets::tip(tr!("More"), Some(tr!("What did not fit in this width")), None, theme));
    named(wrapper, || "chat-more".to_string()).into_any_element()
}

/// The `+` as a row of the list, for a bar that has no room for it.
fn attach_row(view: &WeakEntity<ChatView>) -> PopupMenuItem {
    let view = view.clone();
    crate::controls::menu_item(move |_, _| named(div().w_full().text_size(px(MENU_WORDS)).child(tr!("Attach files")), || "chat-more-attach".to_string()))
        .on_click(move |_, window, cx| {
            view.update(cx, |this, cx| this.pick_files(window, cx)).ok();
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
fn voice_row(view: WeakEntity<ChatView>, label: &'static str) -> PopupMenuItem {
    crate::controls::menu_item(move |_, _| named(div().w_full().text_size(px(MENU_WORDS)).child(label), || "chat-more-voice".to_string()))
        .on_click(move |_, window, cx| {
            view.update(cx, |this, cx| {
                if !this.call_is_on() { this.composer_mic(window, cx); }
            }).ok();
        })
}

/// The wave as a row of the list, for a bar that has no room for it: the words of its tip, and the same press (it asks the window for a conversation with the agent of this Thread in the way that
/// the person chose last, hands-free until they chose to hold to talk; the microphone is opened by nothing here, the window listens once the conversation has begun).
fn wave_row(view: &WeakEntity<ChatView>, agent: &str, on: bool) -> PopupMenuItem {
    let words = SharedString::from(super::voice_call::talk_words(on, agent));
    let view = view.clone();
    crate::controls::menu_item(move |_, _| named(div().w_full().text_size(px(MENU_WORDS)).child(words.clone()), || "chat-more-wave".to_string())).on_click(move |_, window, cx| {
        view.update(cx, |this, cx| {
            if on {
                this.call_pressed(crate::call_panel::CallPanelEvent::End, window, cx);
            } else {
                this.converse_as_chosen(cx);
            }
        })
        .ok();
    })
}

impl ChatView {
    /// What a frame knows of the settings of the Thread, made once for the card's bar.
    pub(super) fn footer_frame(&self, cx: &mut Context<Self>) -> Frame {
        let view = cx.entity().downgrade();
        let setup = self.setup(cx);
        let facts = setup.facts();
        let calm = calm::plan(&facts);
        let extras = Rc::new(calm_rows::rows(&calm, &facts, &self.card_theme, &view));
        Frame { setup, calm, extras }
    }

    /// The bar of the card: the `+` (`clip`), how freely the agent acts, the model's chip, the ring of the context, the voice and the send (`action`) and, in the one row, the words of
    /// the field (`text`), in the places that `Bar` gives them (the owner's A910, way C: the model is in the card's row, as Cursor's field has it; his A1395: so are the mode and the ring, and
    /// the line that stood under the card is gone). What is not the usual (another setting, the plan nearly gone), what the Thread was given and the buttons of plugins stand in the row of
    /// the stacked card, which the card is where one of them is.
// Each part of the bar is a control that the caller has already built; a struct to carry them would be made for this one call.
#[allow(clippy::too_many_arguments)]
    pub(super) fn bar(
        &mut self,
        clip: Option<AnyElement>,
        voice: Option<AnyElement>,
        wave: Option<AnyElement>,
        screen: Option<Entry>,
        action: AnyElement,
        text: Option<AnyElement>,
        frame: &Frame,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let view = cx.entity().downgrade();
        // A control that the bar leaves out is not drawn, and its box is not where it was: the names are made again by the ones drawn now.
        for name in [
            "chat-attach",
            "chat-voice",
            "chat-voice-call",
            "chat-screen",
            "chat-model-picker",
            "chat-usage",
            "chat-context-ring",
            "chat-more",
            "chat-plan-left",
            "chat-omp-settings",
            "composer-plugin-",
            "chat-footer-allow",
            "chat-footer-no-tools",
            "chat-footer-door",
        ] {
            forget_named(name);
        }
        let Frame { setup, calm, .. } = frame;
        let mut entries = Vec::new();
        if let Some(clip) = clip {
            entries.push(Entry::new(Slot::Attach, clip).listed(move |menu, _, _| menu.item(attach_row(&view))));
        }
        entries.extend(self.model_entry(cx, setup, &frame.extras));
        entries.extend(self.settings_entries(cx, setup, calm).unwrap_or_default());
        entries.extend(self.given_entries(cx));
        entries.extend(self.plugin_entries(calm, cx));
        entries.extend(self.ring_entry(setup, calm, cx));
        if let Some(voice) = voice {
            let view = cx.weak_entity();
            let label = self.composer_mic_label(cx);
            entries.push(Entry::new(Slot::Voice, voice).listed(move |menu, _, _| menu.item(voice_row(view.clone(), label))));
        }
        // After the voice, so that where the room is short the two are kept in that order (`Slot::keeping`).
        if let Some(wave) = wave {
            if let Some(agent) = self.voice_menu_agent(cx) {
                let (view, on) = (cx.entity().downgrade(), self.call_is_on());
                entries.push(Entry::new(Slot::Wave, wave).listed(move |menu, _, _| menu.item(wave_row(&view, &agent, on))));
            } else {
                entries.push(Entry::new(Slot::Wave, wave));
            }
        }
        // After the wave, against the voice (`Slot::keeping`): where it is offered it is the rows of the list that stand for it in the overflow.
        entries.extend(screen);
        entries.push(Entry::new(Slot::Send, action));
        // The words of the field are a control of the bar only where the card is one row (`field::Shape::OneRow`): they stand between the `+` and the mode.
        entries.extend(text.map(|text| Entry::new(Slot::Text, text)));
        Bar::new(entries, self.behind.clone(), self.row.seen.clone(), theme, cx).wanting(self.row.wanted).into_any_element()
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
                round_button(("chat-plugin", place), action.icon, theme, HEIGHT)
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
    fn ring_entry(&mut self, setup: &calm_rows::Setup, calm: &calm::Calm, cx: &mut Context<Self>) -> Option<Entry> {
        if !calm.has(Slot::Ring) {
            return None;
        }
        let view = cx.entity().downgrade();
        let live = self.card_theme.clone();
        // What the tray offers about compacting is for the agent of this Thread: it has the command or does not, and what stands in the way of a press (`compact_blocker`, which the palette's `Compact context`
        // asks too). It is written into the cell that the tray reads at every frame that it is open, so that a tray that stays open follows the Thread. What Claude said of its last turn's cache is
        // in the tray as rows, under the words of its tip.
        // And, for an agent that says what its context is made of when it is asked (`/context`), the row that asks.
        let buttons = self.compact.kept.buttons.clone();
        buttons.set(self.tray_buttons(cx));
        // And what the Thread knows of the parts of its context, which the tray draws (`chat::parts`) and, held by the Thread, how the tray stands from one opening to the next.
        let (seen, ui) = (self.compact.kept.seen.clone(), self.compact.kept.ui.clone());
        self.keep_parts_seen(cx);
        let turn = setup.cache.as_ref().map(|_| self.cache_observation(cx).last_request);
        // The ring stands in the card, and its tray opens over the card's top edge, as the first menu of the model does (`newroom::model_menu_gap`).
        let gap = self.above_card_gap();
        // Where the agent said that it compacts by itself, for this model and this window, and only if it said (`ChatLog::compacts_at`).
        let point = self.terminal.read(cx).chat().and_then(|log| log.compacts_at());
        let ring = cursor::usage_ring(setup.usage.as_ref(), turn, point, buttons.clone(), seen.clone(), ui.clone(), live.clone(), &view, setup.cache.as_ref(), gap, cx)?;
        let usage = setup.usage.clone()?;
        Some(Entry::new(Slot::Ring, ring).listed(cursor::usage_menu(usage, turn, point, buttons, seen, ui, live, view)))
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
                Slot::Mode,
                Slot::Other(0),
                Slot::Other(1),
                Slot::Model,
                Slot::Ring,
                Slot::Voice,
                Slot::Send
            ]],
            // Mended to the new fact (the owner's A1395): the model stands at the right of the settings, with the ring, the voice and the send, and was the second control.
            "in the order of the bar, with no overflow where nothing is behind it"
        );
    }

    #[test]
    fn what_does_not_fit_goes_behind_the_overflow_the_other_settings_first() {
        let plan = plan(bar_in(520.0), &five_settings());
        assert_eq!(plan.behind, vec![Slot::Other(0), Slot::Other(1)], "the sandbox and how it asks are the first to go");
        assert_eq!(
            plan.rows,
            vec![vec![Slot::Attach, Slot::Mode, Slot::More, Slot::Model, Slot::Ring, Slot::Voice, Slot::Send]],
            "the overflow stands at the end of the left, where what is behind it would have been, and the model after it"
        );
        assert_eq!(plan.model, None);
    }

    #[test]
    fn a_narrow_pane_keeps_the_send_the_model_and_the_plus_and_the_rest_is_behind_the_overflow() {
        let plan = plan(bar_in(360.0), &five_settings());
        assert_eq!(plan.shown(), vec![Slot::Attach, Slot::More, Slot::Model, Slot::Send]);
        assert_eq!(plan.behind, vec![Slot::Mode, Slot::Other(0), Slot::Other(1), Slot::Ring, Slot::Voice]);
        assert_eq!(plan.rows.len(), 1, "a second row is not how a pane of 360 points makes room");
        assert_eq!(plan.model, None, "the model is as wide as its words where it can be");
    }

    #[test]
    fn at_the_narrowest_one_row_the_model_is_cut_to_what_the_send_and_the_overflow_leave() {
        let width = bar_in(300.0);
        let plan = plan(width, &five_settings());
        assert_eq!(plan.rows, vec![vec![Slot::More, Slot::Model, Slot::Send]], "the overflow, the model and the send, in one row");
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
        assert_eq!(wide.rows, vec![vec![Slot::Attach, Slot::Mode, Slot::More, Slot::Model, Slot::Ring, Slot::Voice, Slot::Send]]);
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
            vec![vec![Slot::Attach, Slot::Mode, Slot::Other(0), Slot::Other(1), Slot::Plugin(0), Slot::Model, Slot::Ring, Slot::Voice, Slot::Send]],
            "at the end of the left, before the model"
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
        assert_eq!(two.rows, vec![vec![Slot::Attach, Slot::Mode, Slot::Other(0), Slot::Other(1), Slot::More, Slot::Model, Slot::Ring, Slot::Voice, Slot::Send]]);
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
    fn the_chip_of_what_is_left_stands_before_the_mode_at_the_left_of_the_row() {
        let plan = plan(bar_in(860.0), &and_left(claude_bar()));
        assert_eq!(plan.behind, vec![]);
        // Mended to the new fact (the owner's A1395): the model is at the right of the row, so the chip that was after it is the first of the settings.
        assert_eq!(plan.rows, vec![vec![Slot::Attach, Slot::Left, Slot::Mode, Slot::Model, Slot::Ring, Slot::Voice, Slot::Send]]);
        let mut slots = vec![Slot::Mode, Slot::Left, Slot::Attach, Slot::Model, Slot::Other(0)];
        slots.sort();
        assert_eq!(slots, vec![Slot::Attach, Slot::Left, Slot::Mode, Slot::Other(0), Slot::Model], "the order of the type is the order of the bar");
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

    /// The bar of `claude_bar` and `count` chips of what the Thread was given: the tools (60 wide), and what was allowed (70) where `count` is two.
    fn given_items(count: usize) -> Vec<Item> {
        let mut items = claude_bar();
        items.extend([60.0, 70.0].into_iter().take(count).enumerate().map(|(place, width)| Item { slot: Slot::Given(place), width }));
        items
    }

    /// The width of the bar of `claude_bar` that holds all of it and no overflow: its controls and the gaps between them.
    fn claude_whole() -> f32 {
        claude_bar().iter().filter(|item| item.slot != Slot::More).map(|item| item.width).sum::<f32>() + GAP * 5.0
    }

    #[test]
    fn the_chips_of_what_the_thread_was_given_stand_after_the_settings_and_before_the_buttons_of_plugins() {
        let mut slots = vec![Slot::Model, Slot::Plugin(0), Slot::Given(1), Slot::Mode, Slot::Given(0), Slot::Other(0), Slot::More];
        slots.sort();
        assert_eq!(
            slots,
            vec![Slot::Mode, Slot::Other(0), Slot::Given(0), Slot::Given(1), Slot::Plugin(0), Slot::More, Slot::Model],
            "the order of the type is the order of the bar"
        );
        let mut kept = vec![Slot::Plugin(0), Slot::Given(1), Slot::Other(5), Slot::Given(0), Slot::Ring];
        kept.sort_by_key(|slot| slot.keeping());
        assert_eq!(kept, vec![Slot::Ring, Slot::Other(5), Slot::Given(0), Slot::Given(1), Slot::Plugin(0)], "the settings are kept before what the Thread was given, and a plugin's button after it");
    }

    #[test]
    fn a_chip_of_what_the_thread_was_given_stands_where_the_room_holds_it_whole_and_is_a_row_of_the_overflow_where_it_does_not() {
        let items = given_items(1);
        let whole = plan(claude_whole() + GAP + 60.0, &items);
        assert_eq!(whole.rows, vec![vec![Slot::Attach, Slot::Mode, Slot::Given(0), Slot::Model, Slot::Ring, Slot::Voice, Slot::Send]], "it stands after the mode in the order of the bar: {whole:?}");
        assert_eq!(whole.behind, vec![], "{whole:?}");
        // A point short it is a row of the list, and the dots stand for it; the rest is as it was.
        let short = plan(claude_whole() + GAP + 60.0 - 1.0, &items);
        assert_eq!(short.rows, vec![vec![Slot::Attach, Slot::Mode, Slot::More, Slot::Model, Slot::Ring, Slot::Voice, Slot::Send]], "{short:?}");
        assert_eq!(short.behind, vec![Slot::Given(0)], "{short:?}");
        // At no width is it lost: it stands in the row or it is a row of the list.
        for pane in 140..1000 {
            let line = plan(bar_in(pane as f32), &items);
            assert!(line.shown().contains(&Slot::Given(0)) != line.behind.contains(&Slot::Given(0)), "at {pane} it stands or it is a row of the list: {line:?}");
        }
    }

    #[test]
    fn the_chips_of_what_the_thread_was_given_each_keep_their_place_and_the_first_that_has_no_room_is_the_first_row_of_the_list() {
        let items = given_items(2);
        let whole = claude_whole() + GAP + 60.0 + GAP + 70.0;
        let both = plan(whole, &items);
        assert_eq!(both.rows, vec![vec![Slot::Attach, Slot::Mode, Slot::Given(0), Slot::Given(1), Slot::Model, Slot::Ring, Slot::Voice, Slot::Send]], "{both:?}");
        let one = plan(whole - 1.0, &items);
        assert_eq!(one.behind, vec![Slot::Given(1)], "what was allowed is a row of the list, and the tools keep their place: {one:?}");
        assert!(one.shown().contains(&Slot::Given(0)) && one.shown().contains(&Slot::More), "{one:?}");
        let none = plan(claude_whole() + GAP + 60.0 - 1.0, &items);
        assert_eq!(none.behind, vec![Slot::Given(0), Slot::Given(1)], "neither has room, and the rows of the list are in the order of the chips: {none:?}");
    }

    #[test]
    fn the_chips_of_what_the_thread_was_given_keep_no_control_in_a_bar_that_would_not_keep_it_without_them() {
        // What stands beside the chips stands without them too, at every width (the chips are kept last of the bar's own controls, `Slot::keeping`).
        let (plain, with) = (claude_bar(), given_items(2));
        for pane in 140..1000 {
            let (without, held) = (plan(bar_in(pane as f32), &plain), plan(bar_in(pane as f32), &with));
            let of = |plan: &Plan| -> Vec<Slot> { plan.shown().into_iter().filter(|slot| !matches!(slot, Slot::More | Slot::Given(_))).collect() };
            for slot in of(&held) {
                assert!(of(&without).contains(&slot), "{slot:?} stands beside the chips and not without them, at {pane}");
            }
        }
    }
}
