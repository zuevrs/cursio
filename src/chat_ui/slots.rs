//! Where the controls at the foot of the card stand, and what is left out when they do not all fit.
//!
//! One row of controls, each 28 high and 4 from the next, the whole row 8 in from the sides and the bottom of the card: the `+`, the model
//! with how much it thinks, the mode, any other setting and the overflow at the left; the ring of the context, the voice and the Send (or
//! Stop) at the right, where the eye ends. Nothing in it wraps and nothing is made smaller to fit: what does not fit goes behind the
//! overflow, which opens the same menus as a list, and the order in which the controls are kept is the order in which they are missed
//! least last (`Slot::keeping`). Only a bar too narrow for the model, the overflow and the send in one line (about 200 points of pane)
//! has a second row, for the model alone: the last resort, and not the rule.
//!
//! This file has the rule (`plan`, a pure function of how wide each control is and how wide the bar is) and the element that applies it
//! (`Bar`). The widths are the controls' own, measured in the frame they are drawn in, so that none is guessed, and the bar that is drawn
//! is the one that was planned for the room it has in that same frame, not the one before.

use super::S1;

/// How high every control of the bar is (the Send button's 28), and the room between one and the next.
pub(super) const HEIGHT: f32 = 28.0;
pub(super) const GAP: f32 = S1;
/// How big the ring of the context is: its stroke is part of this, and the button that holds it is as high as the bar.
pub(super) const RING: f32 = 18.0;
/// How wide the overflow is: round, as high as the bar.
pub(super) const MORE: f32 = HEIGHT;
/// The least that the chip of the model is cut to where the room is short: its disc, the first letters of its name with an ellipsis,
/// and the caret. A bar that cannot give it this much has a second row.
const MODEL_LEAST: f32 = 96.0;
/// What a width is let go over by, so that a sum of fractions that comes to the width does not tip a control out of its row.
const EPS: f32 = 0.01;

/// A control of the bar. They are listed in the order that they stand in, from the left, so that the order of the type is the order of
/// the bar; what is kept first when the room is short is another order (`keeping`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Slot {
    /// The `+` that attaches files.
    Attach,
    /// The model, with how much it thinks inside the chip.
    Model,
    /// How freely the agent acts, for an agent that has modes.
    Mode,
    /// Any other setting, by its place among the agent's others.
    Other(usize),
    /// The overflow: where the controls that did not fit are, as a list.
    More,
    /// How full the context is.
    Ring,
    /// Dictation.
    Voice,
    /// Send, which is Stop while the agent works.
    Send,
}

impl Slot {
    /// Whether it stands at the right of the bar, against the send, and not at the left, after the `+`.
    fn right(self) -> bool {
        matches!(self, Slot::Ring | Slot::Voice | Slot::Send)
    }

    /// How early it is kept when the room is short, the first being 0: the send, the model with how much it thinks, the `+`, the mode,
    /// the voice, the ring, and then the other settings in their own order (the sandbox, how it asks). What a person reaches for to say
    /// something stays longest; a setting that is read and not changed goes first. The overflow is not kept: it is there when
    /// something is not.
    fn keeping(self) -> usize {
        match self {
            Slot::Send | Slot::More => 0,
            Slot::Model => 1,
            Slot::Attach => 2,
            Slot::Mode => 3,
            Slot::Voice => 4,
            Slot::Ring => 5,
            Slot::Other(place) => 6 + place,
        }
    }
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

/// What of `items` stands in a bar that is `width` wide, and what goes behind the overflow. The send and the model are always there, the
/// model cut with an ellipsis when it is wider than what is left (never its level, which is the chip's `chat-model-level` and has its
/// own place); the rest are kept in the order of `Slot::keeping`, as many as fit, and the others stand in the list of the overflow, whose
/// own room is counted only when it is needed. A control that is kept is kept in a wider bar too.
pub(super) fn plan(width: f32, items: &[Item]) -> Plan {
    let of = |slot: Slot| items.iter().find(|item| item.slot == slot).map(|item| item.width);
    let (send, model, more) = (of(Slot::Send).unwrap_or(0.0), of(Slot::Model), of(Slot::More).unwrap_or(MORE));
    let mut rest: Vec<Item> = items.iter().filter(|item| !matches!(item.slot, Slot::Send | Slot::Model | Slot::More)).copied().collect();
    rest.sort_by_key(|item| item.slot.keeping());
    let in_order = |mut slots: Vec<Slot>| {
        slots.sort();
        slots
    };

    if rows(width, model.is_some()) == 2 {
        // The last resort: the model has the first row to itself and the second is the overflow and the send.
        let mut second = vec![Slot::Send];
        if !rest.is_empty() {
            second.insert(0, Slot::More);
        }
        let cut = model.filter(|&model| model > width + EPS).map(|_| width.max(0.0));
        return Plan { rows: vec![vec![Slot::Model], second], behind: in_order(rest.iter().map(|item| item.slot).collect()), model: cut };
    }

    let model_width = model.unwrap_or(0.0);
    // How wide the send, the model and the first `kept` of the others are with the room between them, and the overflow where there are
    // others behind it.
    let held = |kept: usize| {
        let behind = kept < rest.len();
        let count = 1 + usize::from(model.is_some()) + kept + usize::from(behind);
        let words: f32 = rest[..kept].iter().map(|item| item.width).sum();
        send + model_width + words + if behind { more } else { 0.0 } + GAP * (count - 1) as f32
    };
    let kept = (0..=rest.len()).rev().find(|&kept| held(kept) <= width + EPS).unwrap_or(0);
    // Not even the send and the model made it: the model is as wide as what is left, and no less than its least.
    let cut = (held(kept) > width + EPS).then(|| (model_width - (held(kept) - width)).max(MODEL_LEAST.min(model_width)));

    let mut shown: Vec<Slot> = rest[..kept].iter().map(|item| item.slot).collect();
    shown.push(Slot::Send);
    shown.extend(model.map(|_| Slot::Model));
    let behind = in_order(rest[kept..].iter().map(|item| item.slot).collect());
    if !behind.is_empty() {
        shown.push(Slot::More);
    }
    Plan { rows: vec![in_order(shown)], behind, model: cut }
}

#[cfg(test)]
mod tests {
    use super::super::{COLUMN, S4, field};
    use super::*;

    /// The widths that the controls of a session with five settings have in the window (a real font): the `+`, the model with how much it
    /// thinks, the mode, the sandbox, how it asks, the overflow, the ring, the voice and the send.
    fn five_settings() -> Vec<Item> {
        [
            (Slot::Attach, 28.0),
            (Slot::Model, 200.0),
            (Slot::Mode, 100.0),
            (Slot::Other(0), 136.0),
            (Slot::Other(1), 126.0),
            (Slot::More, MORE),
            (Slot::Ring, 28.0),
            (Slot::Voice, 28.0),
            (Slot::Send, 28.0),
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
        assert!((cut + GAP + MORE + GAP + 28.0 - width).abs() < 0.01, "the model is exactly what is left of the row: {cut} of {width}");
        assert!(cut < 200.0 && cut >= MODEL_LEAST, "it is cut, and not below its least: {cut}");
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
        assert_eq!(rows(bar_in(208.0), true), 1);
        assert_eq!(rows(bar_in(207.0), true), 2, "below a bar of {} the model has the row to itself", MODEL_LEAST + 2.0 * GAP + MORE + HEIGHT);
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
        let send = [Item { slot: Slot::Send, width: 28.0 }, Item { slot: Slot::More, width: MORE }];
        assert_eq!(super::plan(bar_in(140.0), &send).rows, vec![vec![Slot::Send]], "and the send alone is a bar");
    }
}
