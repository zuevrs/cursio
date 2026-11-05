//! The shuffle of a stack when the keyboard moves from one pane of the tab to another (`build147`, t5; MonoCode's `60409504`): the two cards that change places are
//! pulled apart, the one that was in front out to the LEFT by `OUT` points, up by `LIFT` and turned `TURN` degrees one way, the one that comes in front out to the
//! RIGHT by `OUT` and turned the other way; they swap places at the widest point (halfway), and are pushed back together in their new places. Time is eased as a
//! smoothstep. A card that is neither of the two (the third of a stack of three) only slides to its new place.
//!
//! This file is the ARITHMETIC, with no window in it (`swing`, so that the numbers are tested at the quarters); `workspace/tab_shuffle.rs` is the state of the
//! shuffles that are going and the drawing of a card that is turned, which is a path (a rounded outline filled with the card's gradient) because the kit's quad
//! cannot be turned.

/// How long the whole shuffle takes, in milliseconds: MonoCode's is of the same order, and Rex's turn of the stack is not seen in a still picture.
pub const MS: u64 = 320;

/// How far the two cards are pulled apart sideways at the widest point, in points.
pub const OUT: f32 = 9.0;

/// How far both are lifted at the widest point, in points.
pub const LIFT: f32 = 2.0;

/// How far each is turned at the widest point, in degrees: the card that leaves back, the one that arrives the other way.
pub const TURN: f32 = 12.0;

/// How a card stands: its box in the stack's own points, and how far it is turned about its middle, in degrees (clockwise is more).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub turn: f32,
}

impl Card {
    /// A card at rest: no turn.
    pub fn at(x: f32, y: f32, w: f32, h: f32) -> Card {
        Card { x, y, w, h, turn: 0.0 }
    }
}

/// What a card does in the shuffle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The card that was in front: out to the left, up and turned back.
    Leaving,
    /// The card that comes in front: out to the right and turned the other way.
    Arriving,
    /// Any other card: it slides to its new place.
    Sliding,
}

/// The smoothstep of `t` (0 to 1 of the shuffle): slow at both ends and quickest in the middle.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How wide the two cards are pulled apart at `t`: 0 at both ends, 1 halfway, the same on the way out as on the way back (it is a half sine of the eased time).
pub fn wide(t: f32) -> f32 {
    (std::f32::consts::PI * ease(t)).sin().max(0.0)
}

/// Where a card that goes from `from` to `to` stands at `t` (0 to 1 of the shuffle). At 0 it is `from` and at 1 it is `to`, whatever its part; a card that leaves
/// or arrives is also pulled out, lifted and turned by `wide(t)`.
pub fn swing(from: Card, to: Card, part: Part, t: f32) -> Card {
    let e = ease(t);
    let mix = |a: f32, b: f32| a + (b - a) * e;
    let out = wide(t);
    let (side, lift, turn) = match part {
        Part::Leaving => (-OUT, LIFT, -TURN),
        Part::Arriving => (OUT, LIFT, TURN),
        Part::Sliding => (0.0, 0.0, 0.0),
    };
    Card { x: mix(from.x, to.x) + side * out, y: mix(from.y, to.y) - lift * out, w: mix(from.w, to.w), h: mix(from.h, to.h), turn: mix(from.turn, to.turn) + turn * out }
}

/// Whether the card that arrives is over the one that leaves: they swap at the widest point, halfway.
pub fn arriving_on_top(t: f32) -> bool {
    t >= 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: Card = Card { x: 0.0, y: 2.0, w: 24.0, h: 20.0, turn: 0.0 };
    const TO: Card = Card { x: 10.0, y: 3.0, w: 20.0, h: 16.0, turn: 0.0 };

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    fn same(a: Card, b: Card) -> bool {
        near(a.x, b.x) && near(a.y, b.y) && near(a.w, b.w) && near(a.h, b.h) && near(a.turn, b.turn)
    }

    #[test]
    fn every_part_begins_where_it_was_and_ends_where_it_goes_to_with_no_turn() {
        for part in [Part::Leaving, Part::Arriving, Part::Sliding] {
            assert!(same(swing(FROM, TO, part, 0.0), FROM), "{part:?} at 0");
            assert!(same(swing(FROM, TO, part, 1.0), TO), "{part:?} at 1");
            // Before the beginning and after the end it stands still.
            assert!(same(swing(FROM, TO, part, -0.5), FROM), "{part:?} before");
            assert!(same(swing(FROM, TO, part, 1.5), TO), "{part:?} after");
        }
    }

    #[test]
    fn at_the_widest_point_the_two_cards_are_nine_points_out_two_up_and_turned_twelve_degrees_the_two_ways() {
        let (mid_x, mid_y) = ((FROM.x + TO.x) / 2.0, (FROM.y + TO.y) / 2.0);
        let leaving = swing(FROM, TO, Part::Leaving, 0.5);
        assert!(near(leaving.x, mid_x - OUT) && near(leaving.y, mid_y - LIFT) && near(leaving.turn, -TURN), "{leaving:?}");
        let arriving = swing(FROM, TO, Part::Arriving, 0.5);
        assert!(near(arriving.x, mid_x + OUT) && near(arriving.y, mid_y - LIFT) && near(arriving.turn, TURN), "{arriving:?}");
        // The size goes from one to the other in a straight line of the eased time, and a card that only slides is not pulled out or turned.
        let sliding = swing(FROM, TO, Part::Sliding, 0.5);
        assert!(near(sliding.x, mid_x) && near(sliding.y, mid_y) && near(sliding.turn, 0.0), "{sliding:?}");
        assert!(near(sliding.w, 22.0) && near(sliding.h, 18.0), "{sliding:?}");
    }

    #[test]
    fn the_way_out_is_the_way_back_turned_round_at_a_quarter_and_at_three_quarters() {
        for part in [Part::Leaving, Part::Arriving] {
            let (early, late) = (swing(FROM, TO, part, 0.25), swing(FROM, TO, part, 0.75));
            // The pull is the same at the two quarters, and it is between nothing and all of it.
            let (a, b) = (wide(0.25), wide(0.75));
            assert!(near(a, b) && a > 0.0 && a < 1.0, "{a} and {b}");
            assert!(early.turn.abs() > 0.0 && near(early.turn.abs() - (late.turn.abs()), 0.0), "{part:?}: {early:?} {late:?}");
            assert!(early.x != FROM.x && late.x != TO.x, "{part:?} is out at both quarters");
        }
        // The eased time is slow at the ends and runs through the middle.
        assert!(ease(0.25) < 0.25 && ease(0.75) > 0.75 && near(ease(0.5), 0.5));
    }

    #[test]
    fn the_card_that_comes_is_over_the_one_that_goes_from_halfway_on() {
        assert!(!arriving_on_top(0.0) && !arriving_on_top(0.49) && arriving_on_top(0.5) && arriving_on_top(1.0));
    }

    #[test]
    fn the_whole_shuffle_is_a_third_of_a_second() {
        assert_eq!(MS, 320);
    }
}
