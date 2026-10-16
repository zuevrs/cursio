//! How the conversation moves: what opens and shuts (`Disclosures`, `reveal`), told as rules of numbers and instants that a test can
//! step through, and the elements that draw them. Every move is one `widgets::Tempo` of Cursor's table, asks `widgets::moves()` first, and
//! where motion is not wanted is the element as it ends up, with no timer started.

use super::*;
use gpui_kit::base::motion::MotionReveal;
use widgets::{Curve, Dur, Tempo};

/// How long a disclosure may have been out of sight and still move when it is seen to have changed: a row that was not drawn for longer
/// than this (it was scrolled away, or the window was not shown) is drawn as it is now, and does not play what it missed.
const STALE: Duration = Duration::from_secs(2);

/// A disclosure that is going from one state to the other: which move it is (it tells one move from the next), how open it was when the
/// move began (a move that is turned round on its way goes on from where it is, and not from an end), and which way it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Moving {
    pub epoch: u32,
    pub from: f32,
    pub open: bool,
}

impl Moving {
    /// How open it is when `done` of its time is gone: `from` at the start, and at the end all open or all shut, to the last bit.
    pub(super) fn way(self, done: f32, curve: Curve) -> f32 {
        let to = if self.open { 1.0 } else { 0.0 };
        if done >= 1.0 { to } else { self.from + (to - self.from) * curve.at(done) }
    }

    /// The move of what goes the other way as this one goes (what shows of a card while it is shut, as the card opens): shut as this is
    /// open, and as open as this is shut, at every moment of the move.
    pub(super) fn inverse(self) -> Moving {
        Moving { epoch: self.epoch, from: 1.0 - self.from, open: !self.open }
    }
}

#[derive(Clone, Copy, Debug)]
struct Moved {
    at: Instant,
    epoch: u32,
    from: f32,
}

#[derive(Clone, Copy, Debug)]
struct Seen {
    open: bool,
    looked: Instant,
    moved: Option<Moved>,
}

/// What opens and shuts in the conversation (the card of a tool, a thought, a line of work, the drawer of to-dos), as each was when it was
/// last looked at. A change that is seen between two looks that are a moment apart is a move, and so it is for a disclosure that is shut
/// by itself (a thought that ends) as for one that is pressed: the move is what is seen, not what caused it.
#[derive(Debug, Default)]
pub(super) struct Disclosures {
    seen: HashMap<String, Seen>,
    count: u32,
}

impl Disclosures {
    /// Looks at the disclosure `key`, drawn `open` or shut as of now, and says whether it is in a move, and which. The first look at a
    /// disclosure is not a move, and neither is a change that was not seen as it came (`STALE`). `wanted` is whether motion is wanted:
    /// where it is not, nothing is a move and nothing is kept.
    pub(super) fn look(&mut self, key: &str, open: bool, tempo: Tempo, now: Instant, wanted: bool) -> Option<Moving> {
        if !wanted {
            return None;
        }
        let Some(seen) = self.seen.get_mut(key) else {
            self.seen.insert(key.to_string(), Seen { open, looked: now, moved: None });
            return None;
        };
        if seen.open != open {
            seen.moved = (now.saturating_duration_since(seen.looked) <= STALE).then(|| {
                self.count += 1;
                // Where it was when it turned: at an end, or on the way of a move that it interrupts.
                let before = Moving { epoch: 0, from: seen.moved.map_or(f32::from(u8::from(seen.open)), |moved| moved.from), open: seen.open };
                let done = seen.moved.map_or(1.0, |moved| fraction(now.saturating_duration_since(moved.at), tempo.time));
                Moved { at: now, epoch: self.count, from: before.way(done, tempo.curve) }
            });
            seen.open = open;
        }
        seen.looked = now;
        // A move is a move for its time and a moment (the last frame of it is the one that draws the end).
        let moved = seen.moved.filter(|moved| now.saturating_duration_since(moved.at) < tempo.time + Dur::INSTANT)?;
        Some(Moving { epoch: moved.epoch, from: moved.from, open })
    }

    /// The user pressed what is at `key`: it is looked at as of now, so that the change that comes of it is a move whatever the time since
    /// it was drawn last (a card that was shut while the conversation was quiet).
    pub(super) fn touched(&mut self, key: &str, now: Instant) {
        if let Some(seen) = self.seen.get_mut(key) {
            seen.looked = now;
        }
    }

    /// All of it is let go of: the conversation began again.
    pub(super) fn clear(&mut self) {
        self.seen.clear();
    }
}

/// How much of `time` has gone, from 0 to 1.
fn fraction(since: Duration, time: Duration) -> f32 {
    if time.is_zero() { 1.0 } else { (since.as_secs_f32() / time.as_secs_f32()).clamp(0.0, 1.0) }
}

/// What opens or shuts, drawn as its move says: it grows from the line that heads it to its height (or goes back to nothing) and comes
/// clear as it grows, clipped to what it has grown to so far. `place` tells this one from the others; `moving` is `None` where nothing moves
/// (the body is then as it is). A body that has shut is nothing at the end of its move.
pub(super) fn reveal(body: impl IntoElement + 'static, place: (&'static str, usize), moving: Option<Moving>, tempo: Tempo) -> AnyElement {
    let Some(moving) = moving else {
        return body.into_any_element();
    };
    // Each move begins its own animation; the reveal keeps what it measured of the body from one move to the next.
    let key = (place.0, fade_key(place.1, u64::from(moving.epoch)));
    widgets::eased(true, body.into_any_element(), key, tempo.time, move |body: AnyElement, done| {
        if done >= 1.0 {
            return if moving.open { body } else { div().into_any_element() };
        }
        let way = moving.way(done, tempo.curve);
        MotionReveal::new(place, way, div().w_full().opacity(way).child(body).into_any_element()).into_any_element()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN: Tempo = Tempo::OPEN;

    fn at(start: Instant, millis: u64) -> Instant {
        start + widgets::ms(millis)
    }

    #[test]
    fn a_disclosure_that_is_seen_for_the_first_time_does_not_move() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        assert_eq!(all.look("tool-1", true, OPEN, start, true), None, "it was open when it came");
        assert_eq!(all.look("tool-1", true, OPEN, at(start, 16), true), None, "and it still is");
        assert_eq!(all.look("tool-2", false, OPEN, at(start, 16), true), None);
    }

    #[test]
    fn a_change_seen_as_it_comes_is_a_move_for_its_time_and_a_moment() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("thought-3", true, OPEN, start, true);
        // The thought ends and shuts of itself: a move from open to shut.
        let moving = all.look("thought-3", false, OPEN, at(start, 16), true).expect("it shut as it was looked at");
        assert_eq!((moving.open, moving.from), (false, 1.0), "from all the way open, going shut");
        let ends = OPEN.time + Dur::INSTANT;
        assert!(all.look("thought-3", false, OPEN, at(start, 16) + OPEN.time / 2, true).is_some(), "still going half way");
        assert!(all.look("thought-3", false, OPEN, at(start, 16) + ends - widgets::ms(1), true).is_some(), "going until its time and a moment");
        assert_eq!(all.look("thought-3", false, OPEN, at(start, 16) + ends, true), None, "then it is shut, and not a move");
    }

    #[test]
    fn two_moves_are_told_apart_and_the_same_move_is_the_same_while_it_lasts() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("fold-0", false, OPEN, start, true);
        let first = all.look("fold-0", true, OPEN, at(start, 10), true).unwrap();
        let again = all.look("fold-0", true, OPEN, at(start, 40), true).unwrap();
        assert_eq!((first.epoch, first.from, first.open), (again.epoch, again.from, again.open), "one move, looked at twice");
        let back = all.look("fold-0", false, OPEN, at(start, 1_000), true).unwrap();
        assert_ne!(back.epoch, first.epoch, "the next move is another");
        assert_eq!((back.from, back.open), (1.0, false));
    }

    #[test]
    fn what_was_out_of_sight_when_it_changed_is_drawn_as_it_is() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("tool-9", true, OPEN, start, true);
        // It was scrolled away, and shut meanwhile: it comes back shut, and does not play a move that is long over.
        assert_eq!(all.look("tool-9", false, OPEN, at(start, 30_000), true), None);
        assert_eq!(all.look("tool-9", false, OPEN, at(start, 30_016), true), None);
    }

    #[test]
    fn what_the_user_presses_moves_whatever_the_time_since_it_was_drawn() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("tool-4", false, OPEN, start, true);
        all.touched("tool-4", at(start, 60_000));
        let moving = all.look("tool-4", true, OPEN, at(start, 60_001), true).expect("pressed after a quiet minute");
        assert_eq!((moving.open, moving.from), (true, 0.0));
    }

    #[test]
    fn a_move_that_is_turned_round_goes_on_from_where_it_is() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("tool-5", true, OPEN, start, true);
        let shutting = all.look("tool-5", false, OPEN, at(start, 10), true).unwrap();
        assert_eq!(shutting.from, 1.0);
        // Half way through its time it is pressed again: the opening begins from how open it is, not from nothing and not from all.
        let half = 10 + (OPEN.time.as_millis() as u64) / 2;
        let turned = all.look("tool-5", true, OPEN, at(start, half), true).unwrap();
        let expected = shutting.way(0.5, OPEN.curve);
        assert!((turned.from - expected).abs() < 1e-4 && turned.from > 0.0 && turned.from < 1.0, "from {} on the way, expected {expected}", turned.from);
        assert!(turned.open && turned.epoch != shutting.epoch);
    }

    #[test]
    fn where_motion_is_not_wanted_nothing_moves_and_nothing_is_kept() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        assert_eq!(all.look("tool-6", true, OPEN, start, false), None);
        assert_eq!(all.look("tool-6", false, OPEN, at(start, 10), false), None, "a change is not a move");
        assert!(all.seen.is_empty(), "no memory is made for a run that has no motion");
    }

    #[test]
    fn a_move_goes_from_where_it_began_to_the_end_it_goes_to_and_stops_there_exactly() {
        let opening = Moving { epoch: 1, from: 0.0, open: true };
        let shutting = Moving { epoch: 2, from: 1.0, open: false };
        for curve in [Curve::OUT_STRONG, Curve::EASE_IN_OUT] {
            assert_eq!((opening.way(0.0, curve), opening.way(1.0, curve)), (0.0, 1.0));
            assert_eq!((shutting.way(0.0, curve), shutting.way(1.0, curve)), (1.0, 0.0));
            let steps: Vec<f32> = (0..=20).map(|step| opening.way(step as f32 / 20.0, curve)).collect();
            assert!(steps.windows(2).all(|pair| pair[0] <= pair[1] + 1e-6), "it only opens while it opens: {steps:?}");
        }
        let from_half = Moving { epoch: 3, from: 0.5, open: true };
        assert_eq!((from_half.way(0.0, Curve::OUT_STRONG), from_half.way(2.0, Curve::OUT_STRONG)), (0.5, 1.0));
    }

    #[test]
    fn what_goes_the_other_way_is_as_shut_as_the_other_is_open_at_every_moment() {
        let opening = Moving { epoch: 1, from: 0.25, open: true };
        for step in 0..=10 {
            let done = step as f32 / 10.0;
            let sum = opening.way(done, Curve::OUT_STRONG) + opening.inverse().way(done, Curve::OUT_STRONG);
            assert!((sum - 1.0).abs() < 1e-5, "at {done} the two are {sum} together");
        }
        assert_eq!(opening.inverse().inverse(), opening);
    }

    #[test]
    fn what_is_let_go_of_is_looked_at_as_new() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("tool-7", true, OPEN, start, true);
        all.clear();
        assert_eq!(all.look("tool-7", false, OPEN, at(start, 10), true), None, "the conversation began again: nothing is remembered");
    }
}
