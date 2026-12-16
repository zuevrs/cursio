//! A row of the tab list whose agent comes to ask for the person, or is done, is lit once and lets the light go: Cursor pulses a task's row for the same two changes, and until now such a
//! row changed its dot and its word and nothing else, which a person who looked away did not see. It is a flash for a CHANGE of state and not motion for work that goes on (the work of
//! an agent is told by one thing that moves, the dotted loader), so it is kept when the system asked for less motion: only a picture that is kept still, and a scripted run that does
//! not show motion, go without it (`widgets::fades`). For that person the light does not come in: it is whole from the start and goes out from 55 per cent of the time on (Cursor's
//! keyframes for Reduce motion), where with motion it comes in 200 ms and goes out slowly over the rest (`light`).
//!
//! The list remembers what state each row was in the last time it was drawn. A row whose state is another now, and is one of those two, is lit; a row that was not drawn in the frame before
//! (it was scrolled out of sight, the list was shut, the tab is new) is seen for the first time and does not flash: it flashes only for a change that happens while it is on the screen.

use super::*;
use crate::design::motion::Curve;
use crate::design::Shaped;
use crate::mark::Status;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// How long the whole of a flash lasts: Cursor's pulse of a task row, 3200 ms.
pub(super) const TOTAL: Duration = Duration::from_millis(3200);

/// How much of the flash the light takes to come (6.25 per cent of it: 200 ms), and, for someone who asked for less motion, how much of it has gone when the light begins to leave
/// (55 per cent): Cursor's keyframes of the pulse are `0` clear, `6.25%` whole and `to` clear, and for Reduce motion `0` whole, `55%` whole and `to` clear.
const COMES: f32 = 0.0625;
const WHOLE_TO: f32 = 0.55;

/// The curve that the light comes on: Cursor's `cubic-bezier(.19, 1, .22, 1)` on the first segment, quick at first and settling at once.
const RISE: Curve = Curve(0.19, 1.0, 0.22, 1.0);

/// The curve that the light goes on: the `ease` of CSS (`cubic-bezier(.25, .1, .25, 1)`), which is what the rest of Cursor's pulse runs on.
const FALL: Curve = Curve(0.25, 0.1, 0.25, 1.0);

/// How much of its colour the wash has when it is whole: 12 per cent.
const SHARE: f32 = 0.12;

/// How clear the light is when `done` of the flash is done. With motion it is out at the start, comes in 6.25 per cent of the time, and then goes out on the `ease` until the end;
/// for someone who asked for less motion nothing travels in and the light is whole from the start until 55 per cent, and goes out from there. It is out at the end either way.
pub(super) fn light(done: f32, rises: bool) -> f32 {
    if done.is_nan() || done >= 1.0 {
        0.0
    } else if rises {
        if done <= 0.0 {
            0.0
        } else if done < COMES {
            RISE.at(done / COMES)
        } else {
            1.0 - FALL.at((done - COMES) / (1.0 - COMES))
        }
    } else if done <= WHOLE_TO {
        1.0
    } else {
        1.0 - FALL.at((done - WHOLE_TO) / (1.0 - WHOLE_TO))
    }
}

/// Whether a row that has come to this state is lit: what asks for the person, and what finished while they were elsewhere. A failure, a limit and the work itself are not.
fn flashes(status: Option<Status>) -> bool {
    matches!(status, Some(Status::Needs | Status::Unseen))
}

/// What the list knows of one row: its state when it was last drawn, and the flash that its last change began, if that change was to a state that flashes.
struct Seen {
    status: Option<Status>,
    flash: Option<(Instant, u32, Status)>,
}

/// What the tab list remembers of its rows between two frames.
#[derive(Default)]
pub(super) struct Flashes {
    seen: RefCell<HashMap<u64, Seen>>,
    asked: RefCell<HashSet<u64>>,
    serial: Cell<u32>,
}

/// A flash that is on: which one it is (a new one for each change, so that the wash begins again) and what state it is for (which colour it has).
pub(super) type Lit = (u32, Status);

impl Flashes {
    /// A frame of the window begins: a row that the frame before did not draw is forgotten, so that the one that comes into sight later is seen for the first time.
    pub(super) fn next_frame(&self) {
        let asked = std::mem::take(&mut *self.asked.borrow_mut());
        self.seen.borrow_mut().retain(|tab, _| asked.contains(tab));
    }

    /// The row of `tab` is drawn in the state `status` at `now`: which flash is on for it, while one is.
    pub(super) fn ask(&self, tab: u64, status: Option<Status>, now: Instant) -> Option<Lit> {
        self.asked.borrow_mut().insert(tab);
        let mut seen = self.seen.borrow_mut();
        let Some(row) = seen.get_mut(&tab) else {
            seen.insert(tab, Seen { status, flash: None });
            return None;
        };
        if row.status != status {
            row.status = status;
            row.flash = status.filter(|status| flashes(Some(*status))).map(|status| {
                self.serial.set(self.serial.get().wrapping_add(1));
                (now, self.serial.get(), status)
            });
        }
        let (began, serial, status) = row.flash?;
        (now.saturating_duration_since(began) < TOTAL).then_some((serial, status))
    }
}

/// The light of a row, to be a child of it that lies over the whole row under what is in it: the row's own corner, so that the light does not reach outside it. The colour is the one of
/// the dot that the row has come to (amber for a row that asks, the colour of done for one that finished), and the light is drawn by the clock of the window (`widgets::now`).
pub(super) fn layer(tab: u64, lit: Option<Lit>, corner: crate::design::Corner, theme: &Theme) -> Option<gpui_kit::AnyElement> {
    let (serial, status) = lit?;
    let colour = if status == Status::Needs { theme.waiting } else { theme.done };
    let id = gpui_kit::ElementId::NamedInteger("tab-flash".into(), (tab << 32) | u64::from(serial));
    let shape = div().absolute().top_0().left_0().right_0().bottom_0().rounded_by(corner);
    let rises = widgets::moves();
    Some(widgets::eased(widgets::fades(), shape, id, TOTAL, move |shape, done| shape.bg(gpui_kit::Hsla { a: SHARE * light(done, rises), ..colour })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    /// One frame of the list in which these rows are drawn: which flash each row has.
    fn frame(flashes: &Flashes, now: Instant, rows: &[(u64, Option<Status>)]) -> Vec<Option<u32>> {
        flashes.next_frame();
        rows.iter().map(|(tab, status)| flashes.ask(*tab, *status, now).map(|(serial, _)| serial)).collect()
    }

    #[test]
    fn a_row_that_comes_to_ask_or_to_be_done_while_it_is_on_the_screen_is_lit_once_and_lets_the_light_go() {
        let (flashes, start) = (Flashes::default(), Instant::now());
        assert_eq!(frame(&flashes, start, &[(1, Some(Status::Working))]), [None], "a row seen for the first time is not lit, whatever it is");
        assert_eq!(frame(&flashes, at(start, 100), &[(1, Some(Status::Working))]), [None], "and a row that stays what it was is not");
        let lit = frame(&flashes, at(start, 200), &[(1, Some(Status::Needs))]);
        assert!(lit[0].is_some(), "the frame in which it comes to ask lights it");
        assert_eq!(frame(&flashes, at(start, 1500), &[(1, Some(Status::Needs))]), lit, "and the same flash is on while it lasts");
        assert_eq!(frame(&flashes, at(start, 200 + TOTAL.as_millis() as u64), &[(1, Some(Status::Needs))]), [None], "it is out when the time of the light is up");
        assert_eq!(frame(&flashes, at(start, 9000), &[(1, Some(Status::Needs))]), [None], "and it does not come again for a row that goes on asking");
        assert!(frame(&flashes, at(start, 10000), &[(1, Some(Status::Unseen))])[0].is_some(), "a row that comes to be done is lit");
    }

    #[test]
    fn a_row_that_comes_to_work_or_to_stop_with_a_fault_or_to_rest_is_not_lit() {
        let (flashes, start) = (Flashes::default(), Instant::now());
        frame(&flashes, start, &[(1, Some(Status::Needs))]);
        for (step, status) in [Some(Status::Working), Some(Status::Failed), Some(Status::Limit), None, Some(Status::Working)].into_iter().enumerate() {
            assert_eq!(frame(&flashes, at(start, 100 * (step as u64 + 1)), &[(1, status)]), [None], "{status:?} does not light a row");
        }
    }

    #[test]
    fn a_row_that_comes_to_ask_from_nothing_is_lit_too() {
        // An agent that was at rest (no mark) and comes to ask is as much a change as one that was at work.
        let (flashes, start) = (Flashes::default(), Instant::now());
        frame(&flashes, start, &[(1, None)]);
        assert!(frame(&flashes, at(start, 50), &[(1, Some(Status::Needs))])[0].is_some());
    }

    #[test]
    fn the_light_of_a_row_that_stops_asking_goes_with_it() {
        let (flashes, start) = (Flashes::default(), Instant::now());
        frame(&flashes, start, &[(1, Some(Status::Working))]);
        assert!(frame(&flashes, at(start, 10), &[(1, Some(Status::Needs))])[0].is_some());
        assert_eq!(frame(&flashes, at(start, 100), &[(1, Some(Status::Working))]), [None], "the row that went back to work is not lit");
    }

    #[test]
    fn each_change_is_a_flash_of_its_own_so_that_the_wash_begins_again() {
        let (flashes, start) = (Flashes::default(), Instant::now());
        frame(&flashes, start, &[(1, Some(Status::Working))]);
        let mut serials = Vec::new();
        for (step, status) in [Status::Needs, Status::Working, Status::Unseen].into_iter().enumerate() {
            if let Some(serial) = frame(&flashes, at(start, 100 * (step as u64 + 1)), &[(1, Some(status))])[0] {
                serials.push(serial);
            }
        }
        assert_eq!(serials.len(), 2, "the change to asking and the change to done");
        assert_ne!(serials[0], serials[1], "two flashes, two ids");
    }

    #[test]
    fn a_row_that_was_not_drawn_in_a_frame_is_forgotten_and_is_seen_for_the_first_time_when_it_comes_back() {
        let (flashes, start) = (Flashes::default(), Instant::now());
        frame(&flashes, start, &[(1, Some(Status::Working)), (2, Some(Status::Working))]);
        // The list was scrolled away or shut: no row was drawn, and the agents went on and came to ask.
        frame(&flashes, at(start, 100), &[]);
        assert_eq!(
            frame(&flashes, at(start, 200), &[(1, Some(Status::Needs)), (2, Some(Status::Unseen))]),
            [None, None],
            "a list that comes into sight does not flash for what happened while it was out of it"
        );
    }

    #[test]
    fn a_row_that_comes_to_ask_does_not_light_the_rows_beside_it() {
        let (flashes, start) = (Flashes::default(), Instant::now());
        frame(&flashes, start, &[(1, Some(Status::Working)), (2, Some(Status::Working)), (3, Some(Status::Unseen))]);
        let said = frame(&flashes, at(start, 50), &[(1, Some(Status::Working)), (2, Some(Status::Needs)), (3, Some(Status::Unseen))]);
        assert_eq!((said[0], said[2]), (None, None));
        assert!(said[1].is_some());
    }

    #[test]
    fn the_light_comes_in_a_moment_and_goes_slowly_without_ever_being_more_than_whole() {
        assert_eq!(light(0.0, true), 0.0, "it is out before it begins");
        assert_eq!(light(1.0, true), 0.0, "and when it is over");
        assert_eq!(light(f32::NAN, true), 0.0);
        let steps: Vec<f32> = (0..=1000).map(|n| light(n as f32 / 1000.0, true)).collect();
        assert!(steps.iter().all(|light| (0.0..=1.0).contains(light)), "it is never more than whole nor less than out");
        let peak = steps.iter().copied().fold(0.0_f32, f32::max);
        assert!(peak >= 0.999, "it is whole at some time");
        let top = steps.iter().position(|light| *light == peak).expect("at a step");
        assert!(top.abs_diff((COMES * 1000.0) as usize) <= 2, "and that is where the time of its coming ends");
        assert!(steps[..=top].windows(2).all(|pair| pair[0] <= pair[1] + 1e-4), "it only comes until it is whole");
        assert!(steps[top..].windows(2).all(|pair| pair[0] + 1e-4 >= pair[1]), "and only goes after it");
        assert!(steps[(WHOLE_TO * 1000.0) as usize] < 0.5, "most of it has gone by the time that Reduce motion says it begins to go");
        assert!(steps[steps.len() - 2] < 0.01, "and it goes out");
    }

    #[test]
    fn the_light_for_someone_who_asked_for_less_motion_is_whole_from_the_start_and_goes_after_55_per_cent() {
        assert_eq!(light(0.0, false), 1.0, "nothing comes in: it is whole at once");
        assert_eq!(light(WHOLE_TO, false), 1.0, "and stays so");
        assert_eq!(light(1.0, false), 0.0, "it is out when it is over");
        let steps: Vec<f32> = (0..=1000).map(|n| light(n as f32 / 1000.0, false)).collect();
        assert!(steps.iter().all(|light| (0.0..=1.0).contains(light)));
        assert!(steps[(WHOLE_TO * 1000.0) as usize..].windows(2).all(|pair| pair[0] + 1e-4 >= pair[1]), "it only goes after its time");
        assert!(steps[steps.len() - 2] < 0.01, "and it goes out");
    }
}
