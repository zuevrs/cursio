//! Tests only: how the cost of a piece of work GROWS with the size of what it is given (the audit `night_scaling_not_quadratic`).
//!
//! A test of a size that a person never meets cannot tell a loop from a loop inside a loop: ten times the input costs ten times the time in
//! one and a hundred times in the other, and the second shows only on the person's biggest day (a Thread of 20,000 updates, a folder of 20,000
//! files). `grow` runs the work at `n`, `4n` and `16n`, three runs at each, and says the EXPONENT between the ends: `log(t(16n) / t(n)) / log 16`,
//! for the time on the thread's own CPU clock (never the wall clock: a loaded machine gives a thread a tenth of a core) and for the most memory
//! held at once (`alloc::peak_of`, which counts only what the thread that ran the work asked for: work that hands a job to another thread is not
//! counted for what that thread does, and a row says so). An exponent of 1 is a loop, 2 is a loop in a loop.
//!
//! `work(n)` is two steps, so that the making of the input is not the thing measured: what the call does before it returns (a generated Thread, a
//! folder, a stream of bytes) is not counted, and the closure that it returns is what is timed and counted. A run whose closure costs under
//! `NOISE` of CPU at the first size is run again with a size four times larger (the clock and the allocator are not exact below that), up to a
//! few times. A 16n run that the first two sizes say would cost more than `GUARD` is not made: the row says so, and its exponent is the one of
//! the two sizes that were (a defect that is quadratic must not take a minute of the gate to be found).
//!
//! Every row prints one line, `SCALE row | n | cpu | peak | exponent time | exponent memory | verdict`, so that a run with `--nocapture` is the table.

use crate::testkit::alloc::peak_of;
use crate::testkit::mutate::thread_cpu_time;
use std::fmt;
use std::time::Duration;

/// A run that costs less CPU than this at the first size tells nothing: the size is made four times larger and the run is made again.
pub const NOISE: Duration = Duration::from_millis(5);

/// What one run of the largest size may be PROJECTED to cost before it is not made, from the two sizes below it.
pub const GUARD: Duration = Duration::from_secs(4);

/// An exponent of time under this and of memory under `LINEAR_MEMORY` is a loop.
pub const LINEAR_TIME: f64 = 1.5;
pub const LINEAR_MEMORY: f64 = 1.3;

/// An exponent under this is worth a name in the report; one above it is a defect.
pub const WATCH_BELOW: f64 = 1.8;

/// What is held at its most under this is the allocator's own business and not the work's (a few small blocks), so it is counted as this much.
const MEMORY_FLOOR: usize = 64 << 10;

/// The sizes of one row are `n`, `4n` and `16n`.
pub const STEPS: [usize; 3] = [1, 4, 16];

/// How many times the size is made larger when the first run is under `NOISE` (4^6 is 4,096 times the size that the row began with).
const GROWTHS: usize = 6;

/// Runs at each size, of which the median is kept.
const RUNS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Time under 1.5 and memory under 1.3: the cost goes with the size.
    Linear,
    /// Under 1.8: named in the report, and looked at again when the code beside it changes.
    Watch,
    /// 1.8 or more in either: ten times the input costs a hundred times.
    Defect,
}

impl fmt::Display for Verdict {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Verdict::Linear => "LINEAR",
            Verdict::Watch => "WATCH",
            Verdict::Defect => "DEFECT",
        })
    }
}

/// The verdict of a pair of exponents.
pub fn verdict_of(time: f64, memory: f64) -> Verdict {
    if time >= WATCH_BELOW || memory >= WATCH_BELOW {
        Verdict::Defect
    } else if time >= LINEAR_TIME || memory >= LINEAR_MEMORY {
        Verdict::Watch
    } else {
        Verdict::Linear
    }
}

/// What one row measured.
#[derive(Clone, Debug)]
pub struct Grown {
    pub row: String,
    /// The three sizes.
    pub n: [usize; 3],
    /// The median CPU of the three runs at each size (the last is the PROJECTED one when `skipped` is set).
    pub cpu: [Duration; 3],
    /// The most memory held at once, the median at each size, in bytes.
    pub peak: [usize; 3],
    /// The exponent of the CPU time and of the memory between the first and the last size (between the first two when the last was not run).
    pub time: f64,
    pub memory: f64,
    /// The exponent of the time of each of the two steps, from `n` to `4n` and from `4n` to `16n`.
    pub legs: [f64; 2],
    /// The 16n run was not made: the first two sizes said it would cost more than `GUARD`.
    pub skipped: bool,
    pub verdict: Verdict,
}

fn millis(took: Duration) -> String {
    let ms = took.as_secs_f64() * 1000.0;
    if ms >= 100.0 { format!("{ms:.0} ms") } else if ms >= 10.0 { format!("{ms:.1} ms") } else { format!("{ms:.2} ms") }
}

fn size_words(bytes: usize) -> String {
    if bytes >= 10 << 20 { format!("{:.0} MiB", bytes as f64 / (1 << 20) as f64) } else if bytes >= 1 << 20 { format!("{:.1} MiB", bytes as f64 / (1 << 20) as f64) } else { format!("{} KiB", bytes >> 10) }
}

impl Grown {
    /// The line of the table.
    pub fn line(&self) -> String {
        let sizes = format!("{} / {} / {}", self.n[0], self.n[1], self.n[2]);
        let cpu = format!(
            "{} / {} / {}{}",
            millis(self.cpu[0]),
            millis(self.cpu[1]),
            millis(self.cpu[2]),
            if self.skipped { " (projected, not run)" } else { "" }
        );
        let peak = format!("{} / {} / {}", size_words(self.peak[0]), size_words(self.peak[1]), size_words(self.peak[2]));
        format!(
            "SCALE {} | {sizes} | {cpu} | {peak} | {:.2} (legs {:.2}, {:.2}) | {:.2} | {}",
            self.row, self.time, self.legs[0], self.legs[1], self.memory, self.verdict
        )
    }

    /// The most CPU of the sizes that were run, which is what a budget is kept against (a row whose work stops growing above a limit of the
    /// code is cheapest at its largest size, and a budget of that would be nothing).
    pub fn largest(&self) -> Duration {
        let run = if self.skipped { &self.cpu[..2] } else { &self.cpu[..] };
        run.iter().copied().max().unwrap_or_default()
    }

    /// Fails with what to read when the row is not a loop: the row, the numbers, and where its work is.
    #[track_caller]
    pub fn assert_linear(&self) {
        assert!(self.verdict == Verdict::Linear, "{}\n  the exponent of time is {:.2} (a loop is 1, a loop in a loop is 2; allowed under {LINEAR_TIME}) and of memory {:.2} (under {LINEAR_MEMORY}); read the function that row `{}` runs for a scan of what came before, started again for each new thing", self.line(), self.time, self.memory, self.row);
    }
}

/// The median of three numbers.
fn median<T: Ord + Copy>(mut three: [T; RUNS]) -> T {
    three.sort();
    three[RUNS / 2]
}

/// One run: what the work cost on this thread's CPU clock, what it held at its most, and what it gave (dropped by the caller after the
/// clock has stopped: the end of a result is not the work).
fn one_run<F: FnOnce() -> R, R>(work: F) -> (Duration, usize, R) {
    let began = thread_cpu_time();
    let (out, peak) = peak_of(work);
    (thread_cpu_time().saturating_sub(began), peak, out)
}

/// The exponent that takes `from` to `to` over a growth of `by` times.
fn exponent(from: f64, to: f64, by: f64) -> f64 {
    (to.max(f64::MIN_POSITIVE) / from.max(f64::MIN_POSITIVE)).ln() / by.ln()
}

/// The knobs of a row that are not its work: the guard and the largest size that the growth of a too small first size may reach.
pub struct Row<'a> {
    name: &'a str,
    n: usize,
    guard: Duration,
    ceiling: usize,
}

/// Begins a row: `n` is the size that the row hopes to cost a few milliseconds at (it is made larger when it does not).
pub fn row(name: &str, n: usize) -> Row<'_> {
    Row { name, n, guard: GUARD, ceiling: usize::MAX / 64 }
}

/// A row that keeps its size: `n` is the size and a first run under `NOISE` does not make it larger. The budgets of `scale_audit_tests` are kept to
/// rows of this kind, because what a budget says is what THIS size costs, and a faster machine must not make it a bigger one.
pub fn fixed(name: &str, n: usize) -> Row<'_> {
    row(name, n).ceiling(n)
}

impl Row<'_> {
    /// A row whose largest run may be projected to cost this much before it is not made.
    pub fn guard(mut self, guard: Duration) -> Self {
        self.guard = guard;
        self
    }

    /// The first size may not be made larger than this by the growth of a first run that was under `NOISE`.
    pub fn ceiling(mut self, ceiling: usize) -> Self {
        self.ceiling = ceiling;
        self
    }

    /// Runs the work at the three sizes and prints the line.
    pub fn grow<F: FnOnce() -> R, R>(self, work: impl Fn(usize) -> F) -> Grown {
        let mut n = self.n.max(1);
        for _ in 0..GROWTHS {
            let ready = work(n);
            let (took, _, out) = one_run(ready);
            drop(out);
            if took >= NOISE || n.saturating_mul(4) > self.ceiling {
                break;
            }
            n *= 4;
        }
        let sizes = [n, n * STEPS[1], n * STEPS[2]];
        let mut cpu = [Duration::ZERO; 3];
        let mut peak = [0_usize; 3];
        let mut skipped = false;
        for (step, size) in sizes.iter().enumerate() {
            if step == 2 {
                // What the first two sizes say the third costs, from the slope between them: a run that would cost more than the guard is not made.
                let slope = exponent(cpu[0].as_secs_f64(), cpu[1].as_secs_f64(), 4.0).max(1.0);
                let projected = cpu[1].as_secs_f64() * 4.0_f64.powf(slope);
                if projected > self.guard.as_secs_f64() {
                    skipped = true;
                    cpu[2] = Duration::from_secs_f64(projected.min(1e6));
                    peak[2] = 0;
                    break;
                }
            }
            let mut took = [Duration::ZERO; RUNS];
            let mut held = [0_usize; RUNS];
            for run in 0..RUNS {
                let ready = work(*size);
                let (spent, most, out) = one_run(ready);
                drop(out);
                (took[run], held[run]) = (spent, most);
            }
            (cpu[step], peak[step]) = (median(took), median(held));
        }
        let floor = |bytes: usize| bytes.max(MEMORY_FLOOR) as f64;
        let last = if skipped { 1 } else { 2 };
        let by = (STEPS[last] as f64).max(1.0);
        let time = exponent(cpu[0].as_secs_f64(), cpu[last].as_secs_f64(), by);
        let memory = exponent(floor(peak[0]), floor(peak[last]), by);
        let legs = [
            exponent(cpu[0].as_secs_f64(), cpu[1].as_secs_f64(), 4.0),
            if skipped { time } else { exponent(cpu[1].as_secs_f64(), cpu[2].as_secs_f64(), 4.0) },
        ];
        let grown = Grown { row: self.name.to_string(), n: sizes, cpu, peak, time, memory, legs, skipped, verdict: verdict_of(time, memory) };
        eprintln!("{}", grown.line());
        grown
    }
}

/// A row with the knobs that it usually has.
pub fn grow<F: FnOnce() -> R, R>(name: &str, n: usize, work: impl Fn(usize) -> F) -> Grown {
    row(name, n).grow(work)
}

/// One run at the size that a person really meets, for the `#[ignore]`d tests that the orchestrator runs alone on a quiet machine: the line is
/// `REAL row | n | cpu | peak`.
pub fn once<F: FnOnce() -> R, R>(name: &str, n: usize, work: impl FnOnce(usize) -> F) -> (Duration, usize) {
    let ready = work(n);
    let (took, held, out) = one_run(ready);
    drop(out);
    eprintln!("REAL {name} | {n} | {} | {}", millis(took), size_words(held));
    (took, held)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hint::black_box;

    /// Work that costs `per` of CPU for each unit of `n`, as a loop that the optimiser cannot take away.
    fn spin(units: u64) -> u64 {
        let mut sum = 0_u64;
        for step in 0..units {
            sum = sum.wrapping_add(black_box(step));
        }
        black_box(sum)
    }

    #[test]
    fn a_loop_has_an_exponent_of_about_one_and_is_linear() {
        let grown = grow("kit/loop", 20_000, |n| move || spin(n as u64 * 50));
        assert!((0.7..1.4).contains(&grown.time), "{}", grown.line());
        assert_eq!(grown.verdict, Verdict::Linear, "{}", grown.line());
        grown.assert_linear();
        assert!(!grown.skipped);
        assert_eq!(grown.n[1], grown.n[0] * 4);
        assert_eq!(grown.n[2], grown.n[0] * 16);
    }

    #[test]
    fn a_loop_in_a_loop_has_an_exponent_of_about_two_and_is_a_defect() {
        // 1,500 x 1,500 is a few milliseconds, and 16 times the size is 256 times the work: the guard of a second keeps the last size from being run.
        let grown = row("kit/quadratic", 1_500).guard(Duration::from_secs(1)).grow(|n| move || (0..n).map(|_| spin(n as u64)).sum::<u64>());
        assert!(grown.time > 1.7, "{}", grown.line());
        assert_eq!(grown.verdict, Verdict::Defect, "{}", grown.line());
        assert!(grown.skipped, "the 16n run would have cost minutes: {}", grown.line());
    }

    #[test]
    fn work_that_does_not_depend_on_the_size_has_an_exponent_of_about_nothing() {
        let grown = grow("kit/constant", 100, |_| move || spin(black_box(2_000_000)));
        assert!(grown.time.abs() < 0.4, "{}", grown.line());
        assert_eq!(grown.verdict, Verdict::Linear);
    }

    #[test]
    fn a_first_size_that_costs_less_than_the_noise_is_made_larger_until_it_does_not() {
        let grown = grow("kit/small", 10, |n| move || spin(n as u64 * 400));
        assert!(grown.n[0] > 10, "{}", grown.line());
        assert_eq!(grown.n[0] % 10, 0);
        assert!(grown.cpu[0] >= NOISE / 2, "{}", grown.line());
    }

    #[test]
    fn the_memory_held_at_once_is_counted_for_the_work_and_not_for_its_input() {
        let grown = grow("kit/memory", 50_000, |n| {
            let input = vec![7_u8; n * 100];
            move || {
                let copy = input.clone();
                spin(n as u64 * 20);
                copy.len()
            }
        });
        // The input is made before the clock begins; what the work holds is the copy that it makes (the first size was made larger: it cost
        // less than the noise).
        assert!(grown.peak[0] >= grown.n[0] * 100, "{}", grown.line());
        assert!(grown.peak[0] < grown.n[0] * 100 * 2, "the input is not counted: {}", grown.line());
        assert!((0.8..1.2).contains(&grown.memory), "{}", grown.line());
    }

    #[test]
    fn memory_that_grows_by_the_square_is_a_defect_even_when_the_time_is_a_loop() {
        let grown = row("kit/square_memory", 40).grow(|n| move || {
            let table = vec![0_u32; n * n];
            spin(n as u64 * 100_000 / 40);
            table.len()
        });
        assert!(grown.memory > 1.8, "{}", grown.line());
        assert_eq!(grown.verdict, Verdict::Defect, "{}", grown.line());
    }

    #[test]
    fn the_verdicts_change_at_the_exponents_that_the_audit_names() {
        assert_eq!(verdict_of(1.0, 1.0), Verdict::Linear);
        assert_eq!(verdict_of(1.49, 1.29), Verdict::Linear);
        assert_eq!(verdict_of(1.5, 1.0), Verdict::Watch);
        assert_eq!(verdict_of(1.0, 1.3), Verdict::Watch);
        assert_eq!(verdict_of(1.79, 1.0), Verdict::Watch);
        assert_eq!(verdict_of(1.8, 1.0), Verdict::Defect);
        assert_eq!(verdict_of(1.0, 2.0), Verdict::Defect);
        assert_eq!(verdict_of(0.0, 0.0), Verdict::Linear, "work that costs nothing more for more is linear enough");
    }

    #[test]
    fn the_median_of_three_is_the_middle_one_in_any_order() {
        assert_eq!(median([3, 1, 2]), 2);
        assert_eq!(median([1, 1, 9]), 1);
        assert_eq!(median([5, 9, 5]), 5);
    }

    #[test]
    fn the_exponent_is_the_log_of_the_ratio_over_the_log_of_the_growth() {
        assert!((exponent(1.0, 16.0, 16.0) - 1.0).abs() < 1e-9);
        assert!((exponent(1.0, 256.0, 16.0) - 2.0).abs() < 1e-9);
        assert!((exponent(2.0, 2.0, 16.0)).abs() < 1e-9);
        assert!(exponent(0.0, 0.0, 16.0).is_finite(), "a cost of nothing is not a division by nothing");
    }

    #[test]
    fn a_line_says_the_row_the_sizes_the_costs_the_peaks_the_exponents_and_the_verdict() {
        let grown = Grown {
            row: "kit/line".into(),
            n: [10, 40, 160],
            cpu: [Duration::from_millis(6), Duration::from_millis(24), Duration::from_millis(96)],
            peak: [100 << 10, 400 << 10, 3 << 20],
            time: 1.0,
            memory: 1.1,
            legs: [1.0, 1.0],
            skipped: false,
            verdict: Verdict::Linear,
        };
        let line = grown.line();
        assert!(line.starts_with("SCALE kit/line | 10 / 40 / 160 | "), "{line}");
        assert!(line.contains("6.00 ms / 24.0 ms / 96.0 ms"), "{line}");
        assert!(line.contains("100 KiB / 400 KiB / 3.0 MiB"), "{line}");
        assert!(line.ends_with("| 1.00 (legs 1.00, 1.00) | 1.10 | LINEAR"), "{line}");
    }
}
