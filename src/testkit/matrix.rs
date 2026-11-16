//! Tests only: the cells of a matrix of damages against a reader (the audit `night_hostile_sessions`). A cell is one reader run against
//! one damage; it passes when the reader did not panic, did not hold more than three times the size of the damaged input at once
//! (and a floor of 24 MiB, which any reader needs to start), and did not use more CPU than a few seconds and a fifth of a second for each
//! megabyte of it. The test program has the crate itself at opt-level 0, which is several times slower than the program that is
//! shipped: the bound is five times the one that is asked of that program (one second for each 50 MB). Every cell prints a line,
//! `MATRIX row | damage | verdict | cost`, so that a run with `--nocapture` is the table itself.

use crate::testkit::alloc::peak_of;
use crate::testkit::mutate::thread_cpu_time;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

fn panic_words(panic: &(dyn std::any::Any + Send)) -> String {
    panic.downcast_ref::<&str>().map(|words| words.to_string()).or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_default()
}

/// The cells of one row, and the lines they print.
pub struct Matrix {
    row: String,
    ran: usize,
    failed: Vec<String>,
}

impl Matrix {
    pub fn new(row: &str) -> Matrix {
        Matrix { row: row.to_string(), ran: 0, failed: Vec::new() }
    }

    /// One cell. `size` is what the damage is worth in bytes of input: the cell may hold three times that at once, and costs CPU in
    /// proportion (a floor of six seconds for what any cell costs, and then a fifth of a second for each megabyte).
    pub fn cell(&mut self, damage: &str, size: u64, work: impl FnOnce() -> Result<(), String>) {
        self.cell_costing(damage, size, 1, 3, work);
    }

    /// A cell whose reader is KNOWN to cost more than the plain bound (the cost was measured and is told in the report, not hidden):
    /// it may hold `times` the `size` instead of three, and each of `rounds` after the first is given a fifth of a second of CPU on
    /// top of the floor (a file read twenty million times, once for each of its lines). The test that passes them says why.
    pub fn cell_costing(&mut self, damage: &str, size: u64, rounds: u64, times: u64, work: impl FnOnce() -> Result<(), String>) {
        let slowest = Duration::from_secs(6) + Duration::from_millis(size / 5_000) + Duration::from_millis(rounds.saturating_sub(1).saturating_mul(200));
        self.judge(damage, size, Some(slowest), times, work);
    }

    /// A cell whose cost is a COUNT: the work says in its own words, by what it counted (the bytes that it copied, the places that it looked at, the rows that it
    /// laid out), whether it held, and the CPU that it took is printed with the cell and is not judged, since the same work costs a quiet machine what it costs a
    /// busy one two or three times over (the page faults of a swap and a memory that others use are counted as the thread's own CPU time, which a count of the
    /// copies of a text is not). It may hold `times` the `size` at once, as `cell_costing` does.
    pub fn cell_counted(&mut self, damage: &str, size: u64, times: u64, work: impl FnOnce() -> Result<(), String>) {
        self.judge(damage, size, None, times, work);
    }

    fn judge(&mut self, damage: &str, size: u64, slowest: Option<Duration>, times: u64, work: impl FnOnce() -> Result<(), String>) {
        self.ran += 1;
        let began = thread_cpu_time();
        let (outcome, held) = peak_of(|| catch_unwind(AssertUnwindSafe(work)));
        let took = thread_cpu_time().saturating_sub(began);
        let late = slowest.filter(|slowest| took > *slowest);
        let most = size.saturating_mul(times).min(usize::MAX as u64 / 2) as usize + (24 << 20);
        let verdict = match outcome {
            Err(panic) => Err(format!("panicked: {}", panic_words(&*panic))),
            Ok(Err(why)) => Err(why),
            Ok(Ok(())) if late.is_some() => Err(format!("took {took:?} of CPU for {size} bytes (bound {:?})", late.unwrap_or_default())),
            Ok(Ok(())) if held > most => Err(format!("held {held} bytes at once for {size} bytes (bound {most})")),
            Ok(Ok(())) => Ok(()),
        };
        let cost = format!("{} ms CPU, {} KiB at most", took.as_millis(), held >> 10);
        match verdict {
            Ok(()) => eprintln!("MATRIX {} | {damage} | ok | {cost}", self.row),
            Err(why) => {
                eprintln!("MATRIX {} | {damage} | FAILED: {why} | {cost}", self.row);
                self.failed.push(format!("{} x {damage}: {why}", self.row));
            }
        }
    }

    /// Prints the count of the row and fails the test when a cell failed (every cell was run: one failure does not hide the others).
    pub fn end(self) {
        eprintln!("MATRIX {}: {} cells, {} failed", self.row, self.ran, self.failed.len());
        assert!(self.failed.is_empty(), "{}", self.failed.join("\n"));
    }
}
