//! The moves that tabs, panes and the pile of parked panes make, with the numbers that Tern 0.9.5 uses (`.par/runs/research18_tern_tabs_panes/
//! evidence/`: `css_drag_drop.txt`, `css_park.txt`, `css_tabswipe.txt`, `small_things.tsv`), said once here: a call site names the move, and
//! `glide_tests.rs` pins each number against the study's table. Tern's `--out` is `cubic-bezier(0.16, 1, 0.3, 1)`, which is the frame's own
//! `Curve::OUT_QUINT`; its `--ease` is `cubic-bezier(0.2, 0.7, 0.2, 1)`. Every move asks `widgets::moves()` before it runs: where motion is
//! not wanted (reduced motion, a scripted run) the thing is at its end at once.

use crate::design::motion::{Curve, Move, ms};
use crate::layout::Rect;
use std::time::Duration;

/// Tern's `--out`.
pub(super) const OUT: Curve = Curve::OUT_QUINT;
/// Tern's `--ease`.
pub(super) const EASE: Curve = Curve(0.2, 0.7, 0.2, 1.0);

/// The box that says where a carried pane would land glides from one zone to the next (`left`, `top`, `width` and `height`, .14 s `--out`).
pub(super) const DROP_BOX: Move = Move { time: ms(140), curve: OUT };
/// The box comes in with a fade (`dropIn`, .22 s `--out`, from opacity 0).
pub(super) const DROP_IN: Move = Move { time: ms(220), curve: OUT };
/// The tabs of the strip that stand between where a carried tab was and where it would go slide aside by one tab (.32 s `--out`).
pub(super) const STRIP_GAP: Move = Move { time: ms(320), curve: OUT };
/// A pane that is carried is half as clear as it was (`.tn-pane.lifted .tn-body`, .2 s `--ease`).
pub(super) const LIFT_DIM: Move = Move { time: ms(200), curve: EASE };
/// How clear a pane that is carried stays.
pub(super) const LIFT_OPACITY: f32 = 0.5;
/// A card comes to the pile from below (`pkArrive`, .42 s `--out`, from 70 points down and opacity 0).
pub(super) const CARD_ARRIVE: Move = Move { time: ms(420), curve: OUT };
/// How far below its place a card starts when it comes to the pile.
pub(super) const CARD_ARRIVE_FROM: f32 = 70.0;
/// The pocket under the pile that a pane is carried to grows to 1.45 of its size under it (`.pk-pile.drop`, .22 s `--out`).
pub(super) const POCKET: Move = Move { time: ms(220), curve: OUT };
/// How much bigger the pocket is with a pane over it.
pub(super) const POCKET_GROWS_TO: f32 = 1.45;
/// A card of the hand goes to its place (`left`, `top` and `transform`, .3 s `--out`).
pub(super) const HAND_GLIDE: Move = Move { time: ms(300), curve: OUT };
/// A card of the hand under the pointer rises 8 points, the one that is chosen 16 (.18 s `--ease`).
pub(super) const HAND_RISE: Move = Move { time: ms(180), curve: EASE };
pub(super) const HAND_RISE_POINTED: f32 = 8.0;
pub(super) const HAND_RISE_CHOSEN: f32 = 16.0;
/// A card of the pile under the pointer rises by itself (`.pk-rise`, .18 s `--ease`).
pub(super) const CARD_RISE: Move = Move { time: ms(180), curve: EASE };
/// What colours a card (idle, at work, asking) fades over when its state changes (.45 s `--ease`).
pub(super) const CARD_COLOUR: Move = Move { time: ms(450), curve: EASE };
/// The pile steps back to this clearness while it lies over the line that is being typed (`.pk-pile.dodge`), and comes back on the pointer.
pub(super) const PILE_DODGE_OPACITY: f32 = 0.28;
/// The pile fades in and out over .25 s `--ease`.
pub(super) const PILE_FADE: Move = Move { time: ms(250), curve: EASE };
/// The strip of colour that says which pane has the keyboard grows from the side the keyboard came from (.26 s).
pub(super) const FOCUS_STRIPE: Move = Move { time: ms(260), curve: OUT };
/// The bell lights a pane for this long (Tern's is .5 s; ours was 300 ms).
pub(super) const BELL: Duration = ms(500);
/// A tab that is at work breathes: its tile pulses as a wave that runs along the row (`tab_pulse`), this far apart from tab to tab.
pub(super) const PULSE_STEP: Duration = ms(200);
/// A swatch of the tab's colour row grows a little under the pointer (.12 s `--ease`).
pub(super) const SWATCH_HOVER: Move = Move { time: ms(120), curve: EASE };

/// How far along its way a move is when `elapsed` of it has gone by: 0 at the start and exactly 1 at the end.
pub(super) fn along(motion: Move, elapsed: Duration) -> f32 {
    if motion.time.is_zero() {
        return 1.0;
    }
    motion.curve.at(elapsed.as_secs_f32() / motion.time.as_secs_f32())
}

/// What lies `t` of the way from `from` to `to`.
pub(super) fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

/// The rectangle that lies `t` of the way from `from` to `to`, side by side.
pub(super) fn lerp_rect(from: Rect, to: Rect, t: f32) -> Rect {
    Rect::new(lerp(from.x, to.x, t), lerp(from.y, to.y, t), lerp(from.w, to.w, t), lerp(from.h, to.h, t))
}
