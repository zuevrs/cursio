//! A row of the agents at work that changes to what asks for the person, or to done, flashes once (b3422: Cursor lights a task row amber for a moment when its agent needs it). Until now such a
//! row changed its dot and its word and nothing else, which a person who looked away did not see. The list remembers what state each row was in the last time it was drawn; a row whose state
//! is another now, and is one of those two, is lit for `widgets::LIGHT` and lets the light go. A row that was not drawn in the frame before (a panel that was shut, a row that came into the list)
//! is seen for the first time and does not flash: it flashes only for a change that happens while it is on the screen.

use crate::rail::Look;
use crate::widgets::LIGHT;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// How much of its colour the wash has when it begins: the amber of a row that asks, at 12 per cent.
pub(super) const FLASH_ALPHA: f32 = 0.12;

/// What the list knows of one row: its state when it was last drawn, and the flash that its last change began, if that change was to a state that flashes.
struct Seen {
    look: Look,
    flash: Option<(Instant, u32)>,
}

/// What the Sessions list remembers of its rows between two frames.
#[derive(Default)]
pub(super) struct Flashes {
    seen: RefCell<HashMap<usize, Seen>>,
    asked: RefCell<HashSet<usize>>,
    serial: Cell<u32>,
}

/// Whether a row that has come to this state is lit.
fn flashes(look: Look) -> bool {
    matches!(look, Look::Waiting | Look::Done)
}

impl Flashes {
    /// A frame of the list begins: no row has been asked about yet.
    pub(super) fn begin(&self) {
        self.asked.borrow_mut().clear();
    }

    /// The row `key` is drawn in `look` at `now`: how long ago its flash began and which flash it is (a new one for each change, so that the wash begins again), while one is going on.
    pub(super) fn ask(&self, key: usize, look: Look, now: Instant) -> Option<(Duration, u32)> {
        self.asked.borrow_mut().insert(key);
        let mut seen = self.seen.borrow_mut();
        let Some(row) = seen.get_mut(&key) else {
            seen.insert(key, Seen { look, flash: None });
            return None;
        };
        if row.look != look {
            row.look = look;
            row.flash = flashes(look).then(|| {
                self.serial.set(self.serial.get().wrapping_add(1));
                (now, self.serial.get())
            });
        }
        let (began, serial) = row.flash?;
        let since = now.saturating_duration_since(began);
        (since < LIGHT).then_some((since, serial))
    }

    /// The frame is over: a row that was not asked about in it is forgotten, so that the one that comes into view later, or when the panel is opened again, is seen for the first time.
    pub(super) fn end(&self) {
        let asked = self.asked.borrow();
        self.seen.borrow_mut().retain(|key, _| asked.contains(key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    /// One frame of the list in which these rows are drawn: what each row's flash says.
    fn frame(flashes: &Flashes, now: Instant, rows: &[(usize, Look)]) -> Vec<Option<Duration>> {
        flashes.begin();
        let said = rows.iter().map(|(key, look)| flashes.ask(*key, *look, now).map(|(since, _)| since)).collect();
        flashes.end();
        said
    }

    #[test]
    fn a_row_that_comes_to_ask_or_to_be_done_while_it_is_on_the_screen_is_lit_once_and_lets_the_light_go() {
        let (flashes, start) = (Flashes::default(), Instant::now());
        assert_eq!(frame(&flashes, start, &[(1, Look::Working)]), [None], "a row seen for the first time is not lit, whatever it is");
        assert_eq!(frame(&flashes, at(start, 100), &[(1, Look::Working)]), [None], "and a row that stays what it was is not");
        assert_eq!(frame(&flashes, at(start, 200), &[(1, Look::Waiting)]), [Some(Duration::ZERO)], "the frame in which it comes to ask lights it");
        assert_eq!(frame(&flashes, at(start, 500), &[(1, Look::Waiting)]), [Some(Duration::from_millis(300))], "and the light is on its way out");
        assert_eq!(frame(&flashes, at(start, 200 + LIGHT.as_millis() as u64), &[(1, Look::Waiting)]), [None], "it is out when the time of the light is up");
        assert_eq!(frame(&flashes, at(start, 5000), &[(1, Look::Waiting)]), [None], "and it does not come again for a row that goes on asking");
        assert_eq!(frame(&flashes, at(start, 6000), &[(1, Look::Done)]), [Some(Duration::ZERO)], "a row that comes to be done is lit");
    }

    #[test]
    fn a_row_that_comes_to_work_or_to_stop_with_a_fault_or_to_rest_is_not_lit() {
        let (flashes, start) = (Flashes::default(), Instant::now());
        frame(&flashes, start, &[(1, Look::Waiting)]);
        for (step, look) in [Look::Working, Look::Error, Look::Idle, Look::Working].into_iter().enumerate() {
            assert_eq!(frame(&flashes, at(start, 100 * (step as u64 + 1)), &[(1, look)]), [None], "{look:?} does not light a row");
        }
    }

    #[test]
    fn the_light_of_a_row_that_stops_asking_goes_with_it() {
        let (flashes, start) = (Flashes::default(), Instant::now());
        frame(&flashes, start, &[(1, Look::Working)]);
        assert_eq!(frame(&flashes, at(start, 10), &[(1, Look::Waiting)]), [Some(Duration::ZERO)]);
        assert_eq!(frame(&flashes, at(start, 100), &[(1, Look::Working)]), [None], "the row that went back to work is not lit");
    }

    #[test]
    fn each_change_is_a_flash_of_its_own_so_that_the_wash_begins_again() {
        let (flashes, start) = (Flashes::default(), Instant::now());
        flashes.begin();
        flashes.ask(1, Look::Working, start);
        flashes.end();
        let mut serials = Vec::new();
        for (step, look) in [Look::Waiting, Look::Working, Look::Done].into_iter().enumerate() {
            flashes.begin();
            if let Some((_, serial)) = flashes.ask(1, look, at(start, 100 * (step as u64 + 1))) {
                serials.push(serial);
            }
            flashes.end();
        }
        assert_eq!(serials.len(), 2, "the change to asking and the change to done");
        assert_ne!(serials[0], serials[1], "two flashes, two ids");
    }

    #[test]
    fn a_row_that_was_not_drawn_in_a_frame_is_forgotten_and_is_seen_for_the_first_time_when_it_comes_back() {
        let (flashes, start) = (Flashes::default(), Instant::now());
        frame(&flashes, start, &[(1, Look::Working), (2, Look::Working)]);
        // The panel was shut: no row was asked about, and the agents went on and came to ask.
        frame(&flashes, at(start, 100), &[]);
        assert_eq!(frame(&flashes, at(start, 200), &[(1, Look::Waiting), (2, Look::Done)]), [None, None], "a panel that is opened does not flash for what happened while it was shut");
    }

    #[test]
    fn a_row_that_comes_to_ask_does_not_light_the_rows_beside_it() {
        let (flashes, start) = (Flashes::default(), Instant::now());
        frame(&flashes, start, &[(1, Look::Working), (2, Look::Working), (3, Look::Done)]);
        let said = frame(&flashes, at(start, 50), &[(1, Look::Working), (2, Look::Waiting), (3, Look::Done)]);
        assert_eq!(said, [None, Some(Duration::ZERO), None]);
    }
}
