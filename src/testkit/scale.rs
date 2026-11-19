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
//! few times. A 16n run that the first two sizes say would cost more than `GUARD` (times the machine's slowness, below) is not made: the row says
//! so, and its exponent is the one of the two sizes that were (a defect that is quadratic must not take a minute of the gate to be found).
//!
//! A budget is a number of milliseconds of CPU that was measured on the Mac mini, and a machine that is slower than the Mac mini (a laptop that is
//! swapping, a build that runs beside) costs every row more with nothing changed in the code: its exponent stays a loop's and its CPU goes up by
//! a factor. `yardstick` is how much slower a core THIS machine gives a thread than the Mac mini's quick core, right now: read on the thread's own CPU
//! clock from a fixed piece of work that is no part of the app, and the LEAST of several readings, so that it follows how quick the core is and not how
//! many others the thread shares it with. `Row::grow` keeps the largest reading that it saw (`Grown::slowness`) so that `budgets::check` scales its bound
//! by it. The exponents are ratios and need no scaling.
//!
//! Every row prints one line, `SCALE row | n | cpu | peak | exponent time | exponent memory | verdict | machine | asked` (the last is the bytes that the
//! work asked the allocator for at each size, `Grown::asked`), so that a run with `--nocapture` is the table.

use crate::testkit::alloc::{asked_by, peak_of};
use crate::testkit::mutate::thread_cpu_time;
use crate::testkit::scratch::Scratch;
use std::cell::{Cell, RefCell};
use std::fmt;
use std::fs::File;
use std::hint::black_box;
use std::time::Duration;

thread_local! {
    /// A clock that stands in for the thread's CPU clock on this thread, set only by the tests of the kit's own arithmetic (`tests::counting`):
    /// they count the steps that their work takes and read that, so that what they say of sizes, medians, the guard and the verdict cannot be
    /// bent by a load or by the system moving the thread to a slower core (`b422`). Nothing else sets it.
    static STAND_IN_CLOCK: Cell<Option<fn() -> Duration>> = const { Cell::new(None) };
}

/// What the clock of the kit says now: the thread's own CPU clock, or the stand-in that a test of the kit installed for this thread.
fn clock() -> Duration {
    match STAND_IN_CLOCK.get() {
        Some(stand_in) => stand_in(),
        None => thread_cpu_time(),
    }
}

/// A run that costs less CPU than this at the first size tells nothing: the size is made four times larger and the run is made again.
pub const NOISE: Duration = Duration::from_millis(5);

/// What one run of the largest size may be PROJECTED to cost before it is not made, from the two sizes below it, on the Mac mini: a slower machine
/// has it times its `slowness` (see `YARDSTICK_OF_THE_MINI`).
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

// ---- the yardstick ----------------------------------------------------------------------------------------------------------------------

/// What `yardstick()` reads on a quick core of the Mac mini (macOS 15, 4 quick cores and 6 slow ones: the machine that the table of
/// `scale_audit_tests/budgets.rs` was measured on), in microseconds: 500, written on 2026-10-30 (fix143 i5, b431). The yardstick is the THIRD SMALLEST
/// of 15 readings of the same work (it was the median of five until then, with 800 here), so it says how quick the core is that the thread has and
/// little of how many others are on it: a reading in which the thread was not run for a moment, or in which a loop beside it took its cache, no
/// longer decides. Beside sixteen busy loops on the slow cores the old one read 2.0 ms at the median, 3.8 at the ninetieth and 7.1 at the most, and a
/// row that cost twice the table was given 7 times it (fix139 i5); this one reads 1.3 ms, 2.0 and 3.8. The medians of 40 readings of this one: 0.47 ms on a
/// quick core when the Mac mini is quiet (the most 0.49), 1.08 on the slow cores (`taskpolicy -b`), 1.3 on them beside the loops, 0.55 at `nice -n 19` beside
/// 48 loops (the ninetieth 0.71: the thread is on a quick core most of the time and on a slow one now and then). 500 is a little over what a quick core
/// reads when it is quiet, so that a quiet mini is held to the table's two and no bound is tighter than the Mac mini's, and a slow core is given 2.2 to 2.6
/// times that, where the rows cost the thread 2.4 to 6 times their figures (the larger numbers are beside other jobs that fill the memory, which the
/// readings follow as well). Seven rows of the table, three times each, with this reading and the old one between the same runs, on the slow cores,
/// beside sixteen loops and beside 48 at `nice -n 19`: the room (the bound over what the row cost; under 1 is a red test) was never under 1.5, as
/// the old one's was never, and at the most 3.7, where the old one's was 9.6. A reading under 500 is a factor of 1, never less (see `slowness_of`).
/// To read it again, on the Mac mini, beside the load of the gate: `cargo test --locked --release --features offscreen
/// testkit::scale::tests::the_yardstick_of_this_machine -- --ignored --nocapture`, and write the `median` of the line `YARDSTICK` that a quiet quick
/// core gives, a little rounded up, with the date; then run the budget tests under `taskpolicy -b` and beside sixteen busy loops, and read the room of
/// every row from its line `SCALE` (the cost of the largest size over the bound that its factor gives).
pub const YARDSTICK_OF_THE_MINI: Duration = Duration::from_micros(YARDSTICK_OF_THE_MINI_US);
const YARDSTICK_OF_THE_MINI_US: u64 = 500;

/// The words of the yardstick's table: 2 MiB, which is more than the nearest cache of a core holds, so that each step may wait for memory.
const YARD_WORDS: usize = 1 << 18;

/// The steps that a reading takes over that table, one multiply and one read and write of a word each.
const YARD_STEPS: usize = 60_000;

/// The pages that each reading asks the machine for afresh (a block that is made, touched in every page and let go of): a machine that is
/// short of memory spends its time here, and the rows of the audit allocate all the time, so a yardstick with no fresh page would not see it.
const YARD_FRESH: usize = 4 << 20;

/// The readings of one `yardstick_files()`, of which the median is kept (a thread that was not run for a moment is in one of them, and a slow machine in all).
const YARD_READINGS: usize = 5;

/// The readings of one `yardstick()`, of which the third smallest is kept (`kept_of`). Many, so that some of them are free of what the load does to a
/// thread (it is taken off its core for a while, a loop beside it takes its cache): fix143 i5 found that with the median of five, which was kept
/// before, a thread on the slow cores beside sixteen busy loops read 2.0 ms at the median and 7.1 ms at the most, while its rows cost 2 times the table.
const YARD_COMPUTE_READINGS: usize = 15;

/// Which of the readings, counting from the least, `yardstick()` keeps: the third. The least would be one reading that was quicker than the rest by
/// chance (the clock is not exact under a few hundred microseconds, and a thread that moves to a quicker core between two readings is a quick core
/// for one of them), and two such readings do not come together.
const YARD_COMPUTE_KEPT: usize = 2;

thread_local! {
    /// The table of the yardstick, made on the first reading of a thread and not counted in it.
    static YARD: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

/// The walk over `table` that depends on nothing but its own numbers: `steps` of a multiply and a read and write of a word.
fn yard_walk(table: &mut [u64], steps: usize) -> u64 {
    let mask = table.len() - 1;
    let mut x = 0x9E37_79B9_7F4A_7C15_u64;
    let mut sum = 0_u64;
    for step in 0..steps {
        x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let at = (x >> 40) as usize & mask;
        table[at] = table[at].wrapping_add(x ^ step as u64);
        sum ^= table[at];
    }
    black_box(sum)
}

/// A fresh block of `bytes` that is touched in every page and let go of.
fn yard_pages(bytes: usize) -> u64 {
    if bytes < 8192 {
        return 0;
    }
    let mut fresh = vec![0_u8; bytes];
    for page in (0..fresh.len()).step_by(4096) {
        fresh[page] = page as u8;
    }
    black_box(u64::from(fresh[4096]))
}

/// One reading's work: the walk, then the fresh block. It reads no clock and calls nothing of the app, so that what it costs is what the
/// machine gives a thread and not what the code of the app does.
fn yard_work(table: &mut [u64]) -> u64 {
    yard_walk(table, YARD_STEPS) ^ yard_pages(YARD_FRESH)
}

/// The reading that `yardstick()` keeps of the readings of one go: the `YARD_COMPUTE_KEPT`-th from the least.
fn kept_of(readings: &mut [Duration]) -> Duration {
    readings.sort();
    readings[YARD_COMPUTE_KEPT.min(readings.len().saturating_sub(1))]
}

/// How long the thread's own CPU clock says a fixed piece of work (`yard_work`: a few milliseconds of integer and memory work) takes right now, on
/// the core that the thread has: the third smallest of `YARD_COMPUTE_READINGS` readings, after one that is thrown away (the clock and the caches are
/// warm, and the table is made). It follows how quick the core is and, little, how many others share it (see `YARDSTICK_OF_THE_MINI`).
pub fn yardstick() -> Duration {
    YARD.with_borrow_mut(|table| {
        if table.is_empty() {
            *table = vec![1; YARD_WORDS];
        }
        black_box(yard_work(table));
        let mut readings = [Duration::ZERO; YARD_COMPUTE_READINGS];
        for reading in &mut readings {
            let began = clock();
            black_box(yard_work(table));
            *reading = clock().saturating_sub(began);
        }
        kept_of(&mut readings)
    })
}

/// The factor for a reading of the yardstick against the Mac mini's: the ratio, and 1 when the reading is the Mac mini's or less (or when there is no
/// figure to divide by).
pub fn slowness_of(reading: Duration, mini: Duration) -> f64 {
    if mini.is_zero() {
        return 1.0;
    }
    (reading.as_secs_f64() / mini.as_secs_f64()).max(1.0)
}

// ---- the yardstick for the rows that read files ----------------------------------------------------------------------------------------

/// What `yardstick_files()` reads on the Mac mini, in microseconds: a little over what it reads when the Mac mini is quiet (1.8 to 2.0 ms), so that a quiet
/// mini has a factor of 1 and the bound is never tighter than the Mac mini's (fix139 i5, b417; read it again with `the_yardstick_of_this_machine`, which
/// prints `YARDFILES`). The yardstick above is a walk over 2 MiB and fresh pages of 4 MiB: it follows what a machine gives a thread to COMPUTE with,
/// on a table that fits the caches. A row that streams the bytes of a file through memory is not the same: `sessions/tail_preview` reads the last 8 MiB
/// of a file into a buffer made for it and goes over it byte by byte (92 percent of its CPU is that pass at opt-level 0, the rest is the read), and a
/// machine that is short of cache and of memory bandwidth (the slow cores beside sixteen burners) costs it more than the walk says, and not by the same
/// factor from one moment to the next. Over 59 rounds on the slow cores alone (`taskpolicy -b`) the row cost from 37 to 56 times the walk and from 7.1
/// to 11.7 times this reading (tenth to ninetieth), and beside sixteen burners from 9.8 to 47 times the walk and from 8.8 to 9.9 times this. The bound
/// that the walk alone gave the row left a room of 1.01 at the least on the slow cores (in an earlier 59 rounds 4 were over it) and 1.37 beside the
/// burners; the larger of the two factors leaves 1.56 and 2.82. A row that reads files (`Row::reads_files`) is scaled by the larger of the two.
/// A reading under this one is a factor of 1, as for the yardstick.
pub const FILE_YARDSTICK_OF_THE_MINI: Duration = Duration::from_micros(FILE_YARDSTICK_OF_THE_MINI_US);
const FILE_YARDSTICK_OF_THE_MINI_US: u64 = 2000;

/// The size of the file that a reading reads whole: what the preview of a session reads from the end of a file of any size.
const YARD_FILE_BYTES: usize = 8 << 20;

/// The distance between the bytes of the buffer that a reading looks at: a cache line, so that every line of it is brought in once.
const YARD_FILE_LINE: usize = 64;

thread_local! {
    /// The folder of the file of the file yardstick, made on the first reading of a thread and not counted in it; it is taken away when the thread
    /// ends.
    static YARD_FILE: RefCell<Option<Scratch>> = const { RefCell::new(None) };
}

/// One reading's work over a file, as a row that reads one does it: the file is opened, asked for its length, and read in one go into a buffer made
/// for it (fresh pages, which the system fills), and then every cache line of the buffer is looked at once. It reads no clock and calls nothing of the app.
fn yard_file_work(path: &std::path::Path) -> u64 {
    use std::io::Read as _;
    let mut file = File::open(path).expect("the file of the yardstick is there");
    let len = file.metadata().expect("a file has a length").len() as usize;
    let mut bytes = Vec::with_capacity(len);
    file.read_to_end(&mut bytes).expect("the file of the yardstick can be read");
    let mut sum = 0_u64;
    for line in bytes.chunks(YARD_FILE_LINE) {
        sum = sum.wrapping_add(u64::from(line[0]));
    }
    black_box(sum)
}

/// How long the thread's own CPU clock says a fixed piece of work over a file (`yard_file_work`: 8 MiB read whole and looked over) takes right now:
/// the median of `YARD_READINGS` readings after one that is thrown away (the file is made, and what it holds is in the cache of the system, as what a row
/// reads is after the row made it).
pub fn yardstick_files() -> Duration {
    YARD_FILE.with_borrow_mut(|made| {
        let dir = made.get_or_insert_with(|| {
            let dir = Scratch::new("yard-file");
            let mut bytes = vec![0_u8; YARD_FILE_BYTES];
            let mut x = 0x2545_F491_4F6C_DD1D_u64;
            for word in bytes.chunks_mut(8) {
                x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                word.copy_from_slice(&x.to_le_bytes()[..word.len()]);
            }
            std::fs::write(dir.create().join("yard.bin"), &bytes).expect("a file in the temporary folder");
            dir
        });
        let path = dir.join("yard.bin");
        black_box(yard_file_work(&path));
        let mut readings = [Duration::ZERO; YARD_READINGS];
        for reading in &mut readings {
            let began = clock();
            black_box(yard_file_work(&path));
            *reading = clock().saturating_sub(began);
        }
        readings.sort();
        readings[YARD_READINGS / 2]
    })
}

/// The folder of this thread's file for the file yardstick, when it has made it.
#[cfg(test)]
fn yard_file_dir() -> Option<std::path::PathBuf> {
    YARD_FILE.with_borrow(|made| made.as_ref().map(|dir| dir.path().to_path_buf()))
}

/// The factor of a row: how many times slower than the Mac mini this machine ran a thread, by the yardstick of compute and, for a row that reads files,
/// by the yardstick of files too: the larger of the two. Never under 1.
pub fn slowness_both(compute: Duration, files: Option<Duration>) -> f64 {
    let by_compute = slowness_of(compute, YARDSTICK_OF_THE_MINI);
    files.map_or(by_compute, |reading| by_compute.max(slowness_of(reading, FILE_YARDSTICK_OF_THE_MINI)))
}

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
    /// The bytes that the work asked the allocator for in all (`alloc::asked_by`), the median at each size: what a row builds and copies, which is the
    /// same on every machine and at every load, as the CPU that it costs is not. 0 for the size that was not run.
    pub asked: [u64; 3],
    /// The exponent of the CPU time and of the memory between the first and the last size (between the first two when the last was not run).
    pub time: f64,
    pub memory: f64,
    /// The exponent of the time of each of the two steps, from `n` to `4n` and from `4n` to `16n`.
    pub legs: [f64; 2],
    /// The 16n run was not made: the first two sizes said it would cost more than `GUARD`.
    pub skipped: bool,
    pub verdict: Verdict,
    /// How many times slower than the Mac mini this machine ran the yardstick while the row was measured (`slowness`): the most of the readings before
    /// the row, before its largest size and after it. 1 for a machine that is the Mac mini or quicker. `budgets::check` scales the bound by it.
    pub slowness: f64,
    /// What the yardstick of files read, at most, while a row that reads files was measured (`Row::reads_files`): `slowness` is the larger of the
    /// factor of this and the factor of the yardstick of compute. None for a row that reads no file.
    pub files: Option<Duration>,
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

/// One run: what the work cost on this thread's CPU clock, what it held at its most, what it asked the allocator for, and what it gave (dropped by the
/// caller after the clock has stopped: the end of a result is not the work).
fn one_run<F: FnOnce() -> R, R>(work: F) -> (Duration, usize, u64, R) {
    let began = clock();
    let ((out, asked), peak) = peak_of(|| asked_by(work));
    (clock().saturating_sub(began), peak, asked, out)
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
    /// The row reads files: its bound is scaled by the yardstick of files too.
    files: bool,
    /// Where the row reads the yardstick of compute: `yardstick`, unless a test of the audit's own proofs says another (`Row::reading_from`).
    reading: fn() -> Duration,
}

/// Begins a row: `n` is the size that the row hopes to cost a few milliseconds at (it is made larger when it does not).
pub fn row(name: &str, n: usize) -> Row<'_> {
    Row { name, n, guard: GUARD, ceiling: usize::MAX / 64, files: false, reading: yardstick }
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

    /// The row reads files (a session's file, a history): the machine's factor is the larger of the yardstick of compute and the yardstick of
    /// files (`yardstick_files`), which says what the machine gives a thread to stream the bytes of a file through memory with.
    pub fn reads_files(mut self) -> Self {
        self.files = true;
        self
    }

    /// The yardstick of compute is read from `reading` and not from `yardstick`: for a test that makes the machine move while a row is measured, as a
    /// load does that moves a thread between a quick core and a slow one (`scale_audit_tests::budgets`, b425), which no run on a real machine does on demand.
    pub fn reading_from(mut self, reading: fn() -> Duration) -> Self {
        self.reading = reading;
        self
    }

    /// Runs the work at the three sizes and prints the line.
    pub fn grow<F: FnOnce() -> R, R>(self, work: impl Fn(usize) -> F) -> Grown {
        let mut machine = (self.reading)();
        let mut machine_files = self.files.then(yardstick_files);
        let mut n = self.n.max(1);
        for _ in 0..GROWTHS {
            let ready = work(n);
            let (took, _, _, out) = one_run(ready);
            drop(out);
            if took >= NOISE || n.saturating_mul(4) > self.ceiling {
                break;
            }
            n *= 4;
        }
        let sizes = [n, n * STEPS[1], n * STEPS[2]];
        let mut cpu = [Duration::ZERO; 3];
        let mut peak = [0_usize; 3];
        let mut asked = [0_u64; 3];
        let mut skipped = false;
        for (step, size) in sizes.iter().enumerate() {
            if step == 2 {
                // The machine may have become slower while the first two sizes were run, and the largest costs most.
                machine = machine.max((self.reading)());
                machine_files = machine_files.map(|before| before.max(yardstick_files()));
                // What the first two sizes say the third costs, from the slope between them: a run that would cost more than the guard is not made.
                // The guard is the Mac mini's, and a machine that is slower than the Mac mini is given as much more as the yardstick says: a row that is a
                // loop costs it more than the guard before it is any more than a loop (the Mac mini kept to its slow cores, `taskpolicy -b`, projected
                // `thread_view/tool_events` to 4.9 s, 3.0 s being its figure on a quick core, and the row was called a loop in a loop).
                let slope = exponent(cpu[0].as_secs_f64(), cpu[1].as_secs_f64(), 4.0).max(1.0);
                let projected = cpu[1].as_secs_f64() * 4.0_f64.powf(slope);
                if projected > self.guard.as_secs_f64() * slowness_both(machine, machine_files) {
                    skipped = true;
                    cpu[2] = Duration::from_secs_f64(projected.min(1e6));
                    peak[2] = 0;
                    break;
                }
            }
            let mut took = [Duration::ZERO; RUNS];
            let mut held = [0_usize; RUNS];
            let mut requested = [0_u64; RUNS];
            for run in 0..RUNS {
                let ready = work(*size);
                let (spent, most, bytes, out) = one_run(ready);
                drop(out);
                (took[run], held[run], requested[run]) = (spent, most, bytes);
            }
            (cpu[step], peak[step], asked[step]) = (median(took), median(held), median(requested));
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
        machine = machine.max((self.reading)());
        machine_files = machine_files.map(|before| before.max(yardstick_files()));
        let slowness = slowness_both(machine, machine_files);
        let grown = Grown { row: self.name.to_string(), n: sizes, cpu, peak, asked, time, memory, legs, skipped, verdict: verdict_of(time, memory), slowness, files: machine_files };
        let files = machine_files.map_or(String::new(), |reading| format!(", files {} us", reading.as_micros()));
        let asked = format!("{} / {} / {} KiB", asked[0] >> 10, asked[1] >> 10, asked[2] >> 10);
        eprintln!("{} | machine {} us{files}, x{:.2} | asked {asked}", grown.line(), machine.as_micros(), grown.slowness);
        grown
    }
}

/// A row with the knobs that it usually has.
pub fn grow<F: FnOnce() -> R, R>(name: &str, n: usize, work: impl Fn(usize) -> F) -> Grown {
    row(name, n).grow(work)
}

/// One run at the size that a person really meets, for the `#[ignore]`d tests that are run alone on a quiet machine: the line is
/// `REAL row | n | cpu | peak`.
pub fn once<F: FnOnce() -> R, R>(name: &str, n: usize, work: impl FnOnce(usize) -> F) -> (Duration, usize) {
    let ready = work(n);
    let (took, held, _, out) = one_run(ready);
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

    thread_local! {
        /// The steps that the work of a counting test has taken on this thread.
        static STEPS: Cell<u64> = const { Cell::new(0) };
    }

    fn steps_so_far() -> Duration {
        Duration::from_nanos(STEPS.get())
    }

    /// A thread whose clock is the count of steps (a step is a nanosecond) until this is dropped. For a test of what the kit does with the
    /// numbers that it reads: the sizes that it picks, the median, the projection that the guard looks at, the exponent and the verdict. With the
    /// CPU clock such a test failed at a load of 40 and passed alone (b422): a thread that the system moves to a slower core in the middle of a
    /// row bends the exponent between two sizes, and a machine that runs the yardstick five times slower gives the guard five times as much, so
    /// that a projection of nine seconds is no longer over it and the row runs for minutes.
    struct Counting;

    fn counting() -> Counting {
        STEPS.set(0);
        STAND_IN_CLOCK.set(Some(steps_so_far));
        Counting
    }

    impl Drop for Counting {
        fn drop(&mut self) {
            STAND_IN_CLOCK.set(None);
        }
    }

    /// Work of `units` steps, counted and not done: the clock of a counting test moves by a nanosecond for each.
    fn counted(units: u64) -> u64 {
        STEPS.set(STEPS.get() + units);
        units
    }

    #[test]
    fn a_loop_in_a_loop_has_an_exponent_of_about_two_and_is_a_defect() {
        let _counting = counting();
        // 1,500 x 1,500 steps is 2.25 ms, under the noise, so the size is made four times larger (6,000: 36 ms; 24,000: 576 ms), and 16 times the
        // size is 256 times the work: the guard of a second keeps the last size from being run, on any machine, because the yardstick of a
        // counted clock reads nothing and the factor of the machine is 1.
        let grown = row("kit/quadratic", 1_500).guard(Duration::from_secs(1)).grow(|n| move || (0..n).map(|_| counted(n as u64)).sum::<u64>());
        assert!((grown.time - 2.0).abs() < 1e-9, "{}", grown.line());
        assert!(grown.time > 1.7, "{}", grown.line());
        assert_eq!(grown.verdict, Verdict::Defect, "{}", grown.line());
        assert!(grown.skipped, "the 16n run would have cost minutes: {}", grown.line());
        assert_eq!(grown.slowness, 1.0, "a counted clock has no slow machine: {}", grown.line());
    }

    #[test]
    fn a_counted_clock_is_this_threads_own_and_goes_when_its_guard_does() {
        assert!(STAND_IN_CLOCK.get().is_none());
        {
            let _counting = counting();
            assert_eq!(clock(), Duration::ZERO);
            counted(5);
            assert_eq!(clock(), Duration::from_nanos(5));
            assert!(std::thread::spawn(|| STAND_IN_CLOCK.get().is_none()).join().expect("the other thread ended"), "another thread reads its CPU clock");
        }
        assert!(STAND_IN_CLOCK.get().is_none(), "the CPU clock is back");
        assert!(yardstick() > Duration::ZERO, "and the yardstick reads it");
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

    #[cfg_attr(windows, ignore = "the loop is quick on Windows, so the row's size grows large and its largest run asks for a table of 100 GiB, an allocation that fails and stops the whole test program")]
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
    fn the_factor_of_the_machine_is_the_ratio_to_the_mini_and_never_under_one() {
        let mini = Duration::from_millis(2);
        assert_eq!(slowness_of(Duration::from_millis(2), mini), 1.0);
        assert_eq!(slowness_of(Duration::from_millis(1), mini), 1.0, "a machine that is quicker than the Mac mini does not make a bound tighter");
        assert_eq!(slowness_of(Duration::ZERO, mini), 1.0);
        assert!((slowness_of(Duration::from_millis(3), mini) - 1.5).abs() < 1e-9);
        assert!((slowness_of(Duration::from_millis(8), mini) - 4.0).abs() < 1e-9);
        assert_eq!(slowness_of(Duration::from_millis(5), Duration::ZERO), 1.0, "no figure for the Mac mini is no scaling, and no division by nothing");
    }

    #[test]
    fn the_yardstick_reads_the_thread_cpu_clock_and_a_row_keeps_the_factor_that_it_was_measured_at() {
        let reading = yardstick();
        assert!(reading > Duration::ZERO, "a few milliseconds of work cost the thread some CPU");
        assert!(reading < Duration::from_secs(2), "{reading:?}: a fixed piece of work is not seconds, on any machine that runs the audit");
        let grown = grow("kit/factor", 20_000, |n| move || spin(n as u64 * 50));
        assert!(grown.slowness >= 1.0, "the factor is never under one: {}", grown.slowness);
        assert!(grown.slowness.is_finite() && grown.slowness < 1000.0, "{}", grown.slowness);
    }

    #[test]
    fn the_yardstick_keeps_a_low_reading_of_many_so_that_a_load_that_took_the_thread_off_its_core_is_not_a_slow_machine() {
        let ms = Duration::from_millis;
        // A quick core in the middle of a load: ten readings were of a thread that was off its core for a while or whose cache was taken (4 to 9
        // ms), five were the core's own (1 ms). The median of these says 5 ms, which is what the unlucky readings say, and the third smallest does
        // not (b431).
        let mut loaded = [ms(5), ms(1), ms(9), ms(1), ms(7), ms(1), ms(6), ms(1), ms(8), ms(5), ms(1), ms(9), ms(6), ms(7), ms(4)];
        assert_eq!(loaded.len(), YARD_COMPUTE_READINGS);
        assert_eq!(kept_of(&mut loaded), ms(1), "the core's own speed shows in its quickest readings");
        // A slow core is slow in every reading, and that is what the machine is: the kept reading is slow.
        assert_eq!(kept_of(&mut [ms(4); YARD_COMPUTE_READINGS]), ms(4));
        // One reading that was quicker than all the rest is chance, and it does not decide; two quick ones are a core that is.
        let mut once = [ms(5); YARD_COMPUTE_READINGS];
        once[7] = ms(1);
        assert_eq!(kept_of(&mut once), ms(5), "one quick reading among slow ones is not the machine");
        let mut twice = once;
        twice[3] = ms(1);
        assert_eq!(kept_of(&mut twice), ms(5), "nor are two: the third decides");
        twice[11] = ms(1);
        assert_eq!(kept_of(&mut twice), ms(1), "three quick readings are a quick core");
        // The order of the readings does not matter, and there is no panic for a short list.
        assert_eq!(kept_of(&mut [ms(3), ms(1), ms(2)]), ms(3));
        assert_eq!(kept_of(&mut [ms(2)]), ms(2));
    }

    #[test]
    fn the_yardstick_of_files_reads_a_fixed_piece_of_work_over_a_file_and_the_folder_goes_with_the_thread() {
        let reading = yardstick_files();
        assert!(reading > Duration::ZERO, "8 MiB read from a file cost the thread some CPU");
        assert!(reading < Duration::from_secs(2), "{reading:?}: a fixed piece of work is not seconds, on any machine that runs the audit");
        let dir = std::thread::spawn(|| {
            yardstick_files();
            let dir = yard_file_dir().expect("a reading made the file");
            assert_eq!(std::fs::metadata(dir.join("yard.bin")).expect("the file is there").len(), YARD_FILE_BYTES as u64);
            dir
        })
        .join()
        .expect("the thread ran");
        // The thread's end takes its folder away (a deadline and no fixed wait: the destructors of a thread run as it ends).
        let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        while dir.exists() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!dir.exists(), "{} was left behind by a thread that ended", dir.display());
    }

    #[test]
    fn a_row_that_reads_files_is_scaled_by_the_larger_of_the_two_yardsticks_and_a_row_that_does_not_by_compute_alone() {
        let (mini, files_mini) = (YARDSTICK_OF_THE_MINI, FILE_YARDSTICK_OF_THE_MINI);
        // The machine is the Mac mini by both: a factor of 1, whatever the row does.
        assert_eq!(slowness_both(mini, None), 1.0);
        assert_eq!(slowness_both(mini, Some(files_mini)), 1.0);
        // Compute is twice as slow and files are as the Mac mini's: a row that reads files has the compute factor.
        assert_eq!(slowness_both(mini * 2, Some(files_mini)), 2.0);
        // Files are three times as slow and compute is the Mac mini's: a row that reads files has 3 and a row that does not has 1.
        assert_eq!(slowness_both(mini, Some(files_mini * 3)), 3.0);
        assert_eq!(slowness_both(mini, None), 1.0, "a row that reads no file is not moved by how slow the reading of files is");
        // Both are quicker than the Mac mini's: never under 1.
        assert_eq!(slowness_both(mini / 2, Some(files_mini / 4)), 1.0);
        // The larger of the two, either way.
        assert_eq!(slowness_both(mini * 4, Some(files_mini * 3)), 4.0);
    }

    #[test]
    fn a_row_that_reads_files_keeps_the_factor_of_the_yardstick_of_files_that_it_saw() {
        let grown = fixed("kit/files", 20_000).reads_files().grow(|n| move || spin(n as u64 * 50));
        assert!(grown.slowness >= 1.0 && grown.slowness.is_finite() && grown.slowness < 1000.0, "{}", grown.slowness);
    }

    /// What a sorted list of readings says, for the line of `the_yardstick_of_this_machine`.
    #[cfg(unix)]
    fn spread(mut seen: Vec<Duration>) -> String {
        seen.sort();
        let us = |at: usize| seen[at.min(seen.len() - 1)].as_micros();
        format!("least {} us | tenth {} us | median {} us | ninetieth {} us | most {} us | of {} readings", us(0), us(seen.len() / 10), us(seen.len() / 2), us(seen.len() * 9 / 10), us(seen.len() - 1), seen.len())
    }

    /// Reads the yardstick many times, a moment apart, and says what to write in `YARDSTICK_OF_THE_MINI` (the `median` on a quiet quick core, rounded up); then the yardstick of files the same way
    /// (the line `YARDFILES`, for `FILE_YARDSTICK_OF_THE_MINI`: fix139 i5); then the two parts of the first on their own (the walk and the fresh
    /// pages) and other sizes of each, which is what chose `YARD_STEPS` and `YARD_FRESH` (fix134 t2).
    #[cfg(unix)]
    #[test]
    #[ignore = "reads the machine; run with --nocapture, beside the load that the gate runs the Mac mini in, to write YARDSTICK_OF_THE_MINI (fix134 t2)"]
    fn the_yardstick_of_this_machine() {
        let seen: Vec<Duration> = (0..200)
            .map(|_| {
                std::thread::sleep(Duration::from_millis(10));
                yardstick()
            })
            .collect();
        let mut load = [0_f64; 3];
        // SAFETY: `getloadavg` writes at most 3 doubles into the array it is given.
        unsafe { libc::getloadavg(load.as_mut_ptr(), 3) };
        eprintln!("YARDSTICK {} | YARDSTICK_OF_THE_MINI now says {} us | load {load:?}", spread(seen), YARDSTICK_OF_THE_MINI.as_micros());
        let files: Vec<Duration> = (0..200)
            .map(|_| {
                std::thread::sleep(Duration::from_millis(10));
                yardstick_files()
            })
            .collect();
        eprintln!("YARDFILES {} | FILE_YARDSTICK_OF_THE_MINI now says {} us | load {load:?}", spread(files), FILE_YARDSTICK_OF_THE_MINI.as_micros());
        let mut table = vec![1_u64; YARD_WORDS];
        for (name, steps, bytes) in [
            ("walk 60,000", 60_000, 0),
            ("walk 400,000", 400_000, 0),
            ("walk 1,000,000", 1_000_000, 0),
            ("pages 1 MiB", 0, 1 << 20),
            ("pages 4 MiB", 0, 4 << 20),
            ("the one of now", YARD_STEPS, YARD_FRESH),
        ] {
            let each: Vec<Duration> = (0..100)
                .map(|_| {
                    std::thread::sleep(Duration::from_millis(10));
                    let began = thread_cpu_time();
                    black_box(yard_walk(&mut table, steps) ^ yard_pages(bytes));
                    thread_cpu_time().saturating_sub(began)
                })
                .collect();
            eprintln!("YARDPART {name}: {}", spread(each));
        }
    }

    #[test]
    fn a_line_says_the_row_the_sizes_the_costs_the_peaks_the_exponents_and_the_verdict() {
        let grown = Grown {
            row: "kit/line".into(),
            n: [10, 40, 160],
            cpu: [Duration::from_millis(6), Duration::from_millis(24), Duration::from_millis(96)],
            peak: [100 << 10, 400 << 10, 3 << 20],
            asked: [1 << 20, 4 << 20, 16 << 20],
            time: 1.0,
            memory: 1.1,
            legs: [1.0, 1.0],
            skipped: false,
            verdict: Verdict::Linear,
            slowness: 1.0,
            files: None,
        };
        let line = grown.line();
        assert!(line.starts_with("SCALE kit/line | 10 / 40 / 160 | "), "{line}");
        assert!(line.contains("6.00 ms / 24.0 ms / 96.0 ms"), "{line}");
        assert!(line.contains("100 KiB / 400 KiB / 3.0 MiB"), "{line}");
        assert!(line.ends_with("| 1.00 (legs 1.00, 1.00) | 1.10 | LINEAR"), "{line}");
    }
}
