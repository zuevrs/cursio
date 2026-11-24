//! Whether the Mac is overloaded (b2026, F47 of the study of the Thread's feel): the one verdict that stood behind the chip `Mac is busy` over the field. That chip is out of the
//! strip (his A1085f: it stood in every Thread all day and told nobody what to do); the verdict and its sampler stay, and nothing in the window draws the verdict now.
//!
//! A Thread that is slow because the Mac is full had nothing that said so, and a person looked for a fault in Cursio. `loadmeter` already reads the
//! processor and the memory of this computer (Settings, Computers, draws them), so the window takes one reading every `POLL` and keeps ONE verdict,
//! which a Thread could ask when it drew its strip (`busy`). The verdict has a memory, so that a build that fills the processor for a second does not
//! make a signal that comes and goes: it comes after `ENTER` high readings in a row, it goes after `LEAVE` calm ones in a row, and between the two
//! it holds. A reading is high from `HIGH`, the share at which the meters of Settings turn to the warning tone, and calm below `CALM_CPU` and
//! `CALM_MEMORY`.
//!
//! `Pressure` is data in, data out: a test makes the readings up. The sampler (`start`) is the one part that reads the machine; a scripted run has
//! none, unless it names a file of made-up readings (`CURSIO_FAKE_LOAD_FILE`, the seam that the meters of Computers have).

use crate::loadmeter::{Reading, WARN_FROM_PERCENT};
use gpui_kit::{App, Global};
use std::time::Duration;

/// The wait between two readings.
pub const POLL: Duration = Duration::from_secs(3);

/// From this share of the processor or of the memory a reading is high.
pub const HIGH: f32 = WARN_FROM_PERCENT;

/// Below this share of the processor, and below `CALM_MEMORY` of the memory, a reading is calm: it counts toward going.
pub const CALM_CPU: f32 = 70.0;
pub const CALM_MEMORY: f32 = 85.0;

/// How many high readings in a row make the Mac busy (nine seconds), and how many calm ones in a row make it not busy again (eighteen).
const ENTER: u32 = 3;
const LEAVE: u32 = 6;

/// What the readings say so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pressure {
    busy: bool,
    high: u32,
    calm: u32,
}

impl Pressure {
    /// Whether the Mac is busy now. Only tests and `busy` below ask it: it stands behind `cfg(test)` with that one.
    #[cfg(test)]
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// Takes one reading and says whether the verdict changed by it. A reading that has no processor share (the first of a sampler: the share is the
    /// difference of two counts) is neither high nor calm by it, and says what it can of the memory.
    pub fn sample(&mut self, reading: &Reading) -> bool {
        let high = reading.cpu.is_some_and(|cpu| cpu >= HIGH) || reading.memory >= HIGH;
        let calm = reading.cpu.is_none_or(|cpu| cpu < CALM_CPU) && reading.memory < CALM_MEMORY;
        let before = self.busy;
        self.high = if high { self.high.saturating_add(1) } else { 0 };
        self.calm = if calm { self.calm.saturating_add(1) } else { 0 };
        if !self.busy && self.high >= ENTER {
            self.busy = true;
        } else if self.busy && self.calm >= LEAVE {
            self.busy = false;
            self.high = 0;
        }
        before != self.busy
    }

    /// A reading that could not be taken: what comes next starts the count again, for a verdict is made of readings that follow one another.
    pub fn lost(&mut self) {
        self.high = 0;
        self.calm = 0;
    }

    /// A verdict that a test says, with the memory that goes with it.
    #[cfg(test)]
    pub(crate) fn said(busy: bool) -> Self {
        Self { busy, high: if busy { ENTER } else { 0 }, calm: 0 }
    }
}

/// The verdict of the window, kept in the app so that every Thread reads the same one.
#[derive(Default)]
struct Verdict(Pressure);

impl Global for Verdict {}

/// Whether the Mac is overloaded now, as the last readings say. False until the sampler has had its readings, and where there is none. Only tests ask it since the chip that told it
/// was taken out (his A1085f), so it stands behind `cfg(test)`, as `dead_rules` asks of what only a test reads; the verdict and the sampler are kept, and what asks the Mac's state next
/// takes the `cfg` off.
#[cfg(test)]
pub fn busy(cx: &App) -> bool {
    cx.try_global::<Verdict>().is_some_and(|verdict| verdict.0.busy())
}

/// A test says that the Mac is busy, or that it is not.
#[cfg(test)]
pub(crate) fn say(cx: &mut App, busy: bool) {
    cx.set_global(Verdict(Pressure::said(busy)));
}

/// Starts the readings: one every `POLL`, taken off the window's thread (a volume that is slow to answer must not stop a frame), and the windows are
/// drawn again when the verdict changes. The verdict itself is kept by the app for as long as it runs.
pub fn start(cx: &mut App) {
    use std::sync::{Arc, Mutex};
    cx.set_global(Verdict::default());
    let sampler = Arc::new(Mutex::new(crate::loadmeter::Sampler::here()));
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(POLL).await;
            let taken = sampler.clone();
            let reading = cx.background_executor().spawn(async move { taken.lock().ok().and_then(|mut sampler| sampler.sample()) }).await;
            let changed = cx.update(|cx| {
                let verdict = &mut cx.global_mut::<Verdict>().0;
                match reading {
                    Some(reading) => verdict.sample(&reading),
                    None => {
                        verdict.lost();
                        false
                    }
                }
            });
            if changed {
                cx.update(|cx| cx.refresh_windows());
            }
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(cpu: Option<f32>, memory: f32) -> Reading {
        Reading { cpu, memory, disk: 40.0, at: 0 }
    }

    fn feed(pressure: &mut Pressure, cpu: f32, memory: f32, times: usize) -> Vec<bool> {
        (0..times).map(|_| pressure.sample(&reading(Some(cpu), memory))).collect()
    }

    #[test]
    fn three_high_readings_in_a_row_make_the_mac_busy_and_two_do_not() {
        let mut pressure = Pressure::default();
        assert_eq!(feed(&mut pressure, 97.0, 50.0, 2), [false, false]);
        assert!(!pressure.busy(), "two readings are a spike");
        assert_eq!(feed(&mut pressure, 97.0, 50.0, 1), [true], "the third says so, and says that it changed");
        assert!(pressure.busy());
        assert_eq!(feed(&mut pressure, 97.0, 50.0, 3), [false, false, false], "a verdict that holds does not change again");
    }

    #[test]
    fn a_reading_that_is_not_high_starts_the_count_again() {
        let mut pressure = Pressure::default();
        feed(&mut pressure, 97.0, 50.0, 2);
        feed(&mut pressure, 80.0, 50.0, 1);
        feed(&mut pressure, 97.0, 50.0, 2);
        assert!(!pressure.busy(), "2 and 2 with a lull between them are not 3 in a row");
        feed(&mut pressure, 97.0, 50.0, 1);
        assert!(pressure.busy());
    }

    #[test]
    fn the_memory_alone_is_enough_and_so_is_the_processor_alone() {
        let mut memory = Pressure::default();
        feed(&mut memory, 5.0, 96.0, 3);
        assert!(memory.busy(), "a processor at rest and a memory that is full");
        let mut cpu = Pressure::default();
        feed(&mut cpu, 99.0, 30.0, 3);
        assert!(cpu.busy());
        let mut neither = Pressure::default();
        feed(&mut neither, 89.9, 89.9, 30);
        assert!(!neither.busy(), "HIGH is where the meters of Settings turn amber, and a hair below it is not that");
    }

    #[test]
    fn it_goes_after_six_calm_readings_in_a_row_and_holds_between() {
        let mut pressure = Pressure::said(true);
        feed(&mut pressure, 60.0, 50.0, 5);
        assert!(pressure.busy(), "five calm readings are not six");
        feed(&mut pressure, 75.0, 50.0, 1);
        feed(&mut pressure, 60.0, 50.0, 5);
        assert!(pressure.busy(), "a reading between calm and high stops the count of the calm ones, and the verdict holds");
        assert_eq!(feed(&mut pressure, 60.0, 50.0, 1), [true], "the sixth calm one in a row ends it, and says that it changed");
        assert!(!pressure.busy());
    }

    #[test]
    fn a_memory_that_is_not_calm_keeps_a_busy_mac_busy() {
        let mut pressure = Pressure::said(true);
        feed(&mut pressure, 10.0, 86.0, 20);
        assert!(pressure.busy(), "a memory at 86 is not calm (below 85 is), so a busy Mac stays busy while the memory stays there");
        feed(&mut pressure, 10.0, 84.0, 6);
        assert!(!pressure.busy());
    }

    #[test]
    fn the_first_reading_of_a_sampler_has_no_processor_share_and_is_not_high_by_it() {
        let mut pressure = Pressure::default();
        for _ in 0..10 {
            pressure.sample(&reading(None, 40.0));
        }
        assert!(!pressure.busy());
        let mut counted = Pressure::said(true);
        for _ in 0..6 {
            counted.sample(&reading(None, 40.0));
        }
        assert!(!counted.busy(), "and a memory that is calm counts as calm without it");
    }

    #[test]
    fn a_reading_that_was_lost_starts_both_counts_again() {
        let mut pressure = Pressure::default();
        feed(&mut pressure, 97.0, 50.0, 2);
        pressure.lost();
        feed(&mut pressure, 97.0, 50.0, 1);
        assert!(!pressure.busy(), "the two before the gap are not counted with the one after it");
        let mut going = Pressure::said(true);
        feed(&mut going, 20.0, 50.0, 5);
        going.lost();
        feed(&mut going, 20.0, 50.0, 1);
        assert!(going.busy());
    }

    #[test]
    fn the_numbers_are_the_ones_the_meters_of_settings_use() {
        assert_eq!(HIGH, crate::loadmeter::WARN_FROM_PERCENT);
        const { assert!(CALM_CPU < HIGH && CALM_MEMORY < HIGH, "a calm reading is below a high one, with room between them") };
        assert_eq!(POLL, Duration::from_secs(3));
    }
}
