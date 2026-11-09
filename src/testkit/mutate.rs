//! A small deterministic mutator for the tests that feed a parser what a stranger might write: bit flips, cuts at every byte,
//! chunks repeated, dropped and swapped, numbers too big for what reads them, the bytes that begin or end things in a terminal
//! or in JSON (NUL, ESC, BEL, ST), invalid UTF-8, a long run of one byte. No crate, no clock, no file: an xorshift with a seed
//! of its own for each test, so a failure is the same on every machine and the input that did it is in the message.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

/// How many inputs each target is given (the cuts of the corpus count among them).
pub const INPUTS: usize = 20_000;

/// The longest thread CPU time that one input may take a parser. Five seconds is a hang or a quadratic, which is what this
/// is for: measured on the thread's own CPU clock (`CLOCK_THREAD_CPUTIME_ID`) rather than the wall clock alone because a load
/// of 100 gave 20.33 s of wall time on 2026-10-21 while the thread waited for the scheduler.
pub const LIMIT: Duration = Duration::from_secs(5);

/// A very large wall-clock second bound (a minute) so that an input that sleeps or blocks for ever is caught too.
pub const WALL_LIMIT: Duration = Duration::from_secs(60);

/// The current thread's cumulative CPU time (`CLOCK_THREAD_CPUTIME_ID`), so waiting for the OS scheduler under load is not
/// counted against a parser's per-input bound (or against the ratio of two timings: `palette::goto`).
#[cfg(unix)]
pub fn thread_cpu_time() -> Duration {
    // SAFETY: `ts` is zero-initialized and `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` writes it in place.
    unsafe {
        let mut ts: libc::timespec = std::mem::zeroed();
        assert_eq!(libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts), 0);
        Duration::new(ts.tv_sec.max(0) as u64, ts.tv_nsec.clamp(0, 999_999_999) as u32)
    }
}

/// The same on Windows, from the cycles that the system counts for a thread (`QueryThreadCycleTime`). The time that it keeps for a thread
/// (`GetThreadTimes`) moves in steps of the scheduler's tick, 15.6 ms, which is more than the work that a yardstick reads and than the room between
/// a bound and the work that is held to it, and a clock that reads nothing (as this one did) lets every bound hold and makes every wait for so much
/// CPU last for ever. The cycles are turned into time by the rate that `cycles_per_second` reads once.
#[cfg(windows)]
pub fn thread_cpu_time() -> Duration {
    Duration::from_secs_f64(thread_cycles() as f64 / cycles_per_second())
}

/// The cycles that the calling thread has run.
#[cfg(windows)]
fn thread_cycles() -> u64 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut std::ffi::c_void;
        fn QueryThreadCycleTime(thread: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
    }
    let mut cycles = 0_u64;
    // SAFETY: `GetCurrentThread` gives the pseudo handle of the calling thread, which is never closed, and `cycles` is a word that the call writes in place.
    let read = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut cycles) };
    assert!(read != 0, "the system tells the cycles that this thread has run");
    cycles
}

/// How many of those cycles make a second: read once, by the thread that asks first, from a few short windows of spinning of which the quickest rate
/// is kept. A thread that the system takes off its core in the middle of a window has fewer cycles in it than the window's wall time says, and never
/// more, so the quickest is the nearest to the truth.
#[cfg(windows)]
fn cycles_per_second() -> f64 {
    static RATE: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *RATE.get_or_init(|| {
        let mut quickest = 0.0_f64;
        for _ in 0..8 {
            let began = Instant::now();
            let first = thread_cycles();
            while began.elapsed() < Duration::from_millis(2) {
                std::hint::spin_loop();
            }
            let cycles = thread_cycles() - first;
            quickest = quickest.max(cycles as f64 / began.elapsed().as_secs_f64());
        }
        assert!(quickest > 0.0, "the cycles of a thread that spun for a few milliseconds are not none");
        quickest
    })
}

/// xorshift64*: enough to pick among a few dozen mutations.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn word(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A number below `n` (0 when there is no room for another).
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.word() % n as u64) as usize }
    }
}

/// What ends, begins or confuses things in a terminal, in JSON and in text.
const PIECES: &[&[u8]] = &[
    b"\0", b"\x1b", b"\x07", b"\x1b\\", b"\x18", b"\x1a", b"\x1b]", b"\x1b_", b"\x1bP", b"\x9c", b"\r", b"\n", b"\r\n", b"\"", b"\\",
    b"\\u0000", b"\\ud800", b"{", b"}", b"[", b"]", b",", b":", b";", b"=", b"null", b"true", b"\xff", b"\xfe\xff", b"\xc3\x28",
    b"\xe2\x82", b"\xf0\x9f\x92", b"\xed\xa0\x80", b"\xc0\xaf",
];

/// Numbers that are too big for the type that reads them, and what is not a number.
const NUMBERS: &[&str] = &[
    "-1", "255", "256", "65535", "65536", "2147483647", "2147483648", "4294967295", "4294967296", "9223372036854775807",
    "9223372036854775808", "18446744073709551616", "1e999", "-1e999", "0.1e-999", "99999999999999999999999999999999999999",
];

/// A piece of `len` bytes at a place of `bytes` (empty when there are none).
fn chunk(rng: &mut Rng, len: usize) -> std::ops::Range<usize> {
    if len == 0 {
        return 0..0;
    }
    let size = 1 + rng.below(len.min(64));
    let at = rng.below(len - size + 1);
    at..at + size
}

/// `input` changed by one to three of the mutations; `donors` are what a piece may be taken from.
pub fn mutate(rng: &mut Rng, input: &[u8], donors: &[Vec<u8>]) -> Vec<u8> {
    let mut out = input.to_vec();
    for _ in 0..1 + rng.below(3) {
        match rng.below(11) {
            0 if !out.is_empty() => {
                let at = rng.below(out.len());
                out[at] ^= 1 << rng.below(8);
            }
            1 if !out.is_empty() => {
                let at = rng.below(out.len());
                out[at] = rng.word() as u8;
            }
            2 => out.truncate(rng.below(out.len() + 1)),
            3 => {
                let range = chunk(rng, out.len());
                out.drain(range);
            }
            4 => {
                let range = chunk(rng, out.len());
                let copy = out[range.clone()].to_vec();
                out.splice(range.end..range.end, copy);
            }
            5 if out.len() > 4 => {
                let (a, b) = (chunk(rng, out.len()), chunk(rng, out.len()));
                let (first, second) = if a.start <= b.start { (a, b) } else { (b, a) };
                if first.end <= second.start {
                    let (one, two) = (out[first.clone()].to_vec(), out[second.clone()].to_vec());
                    out.splice(second, one);
                    out.splice(first, two);
                }
            }
            6 => {
                let piece = PIECES[rng.below(PIECES.len())];
                let at = rng.below(out.len() + 1);
                out.splice(at..at, piece.iter().copied());
            }
            7 => {
                let number = NUMBERS[rng.below(NUMBERS.len())].as_bytes();
                match out.iter().position(u8::is_ascii_digit) {
                    Some(start) => {
                        let end = start + out[start..].iter().take_while(|byte| byte.is_ascii_digit()).count();
                        out.splice(start..end, number.iter().copied());
                    }
                    None => {
                        let at = rng.below(out.len() + 1);
                        out.splice(at..at, number.iter().copied());
                    }
                }
            }
            8 => {
                let at = rng.below(out.len() + 1);
                let byte = if out.is_empty() { b'a' } else { out[rng.below(out.len())] };
                let run = 1 + rng.below(6000);
                out.splice(at..at, std::iter::repeat_n(byte, run));
            }
            9 if !donors.is_empty() => {
                let donor = &donors[rng.below(donors.len())];
                let range = chunk(rng, donor.len());
                let at = rng.below(out.len() + 1);
                out.splice(at..at, donor[range].iter().copied());
            }
            10 => {
                let junk: Vec<u8> = (0..1 + rng.below(16)).map(|_| rng.word() as u8).collect();
                let at = rng.below(out.len() + 1);
                out.splice(at..at, junk);
            }
            _ => {}
        }
    }
    out
}

/// `bytes` cut into one to five pieces at places of the rng's choosing (what a pipe may do to a stream).
pub fn pieces<'a>(rng: &mut Rng, bytes: &'a [u8]) -> Vec<&'a [u8]> {
    let mut cuts: Vec<usize> = (0..rng.below(5)).map(|_| rng.below(bytes.len() + 1)).collect();
    cuts.sort_unstable();
    let (mut parts, mut from) = (Vec::new(), 0);
    for cut in cuts {
        parts.push(&bytes[from..cut]);
        from = cut;
    }
    parts.push(&bytes[from..]);
    parts
}

/// Runs `work` and fails when it took longer than `LIMIT` times `times` of thread CPU time (the big inputs, which are one
/// input of a size that is many of the others) or `WALL_LIMIT` of wall time, saying what it was. Measured by the thread's
/// CPU clock rather than the wall clock alone because a load of 100 gave 20.33 s of wall time on 2026-10-21 while the thread
/// waited for the scheduler.
pub fn within<T>(what: &str, times: u32, work: impl FnOnce() -> T) -> T {
    within_limits(what, LIMIT * times, WALL_LIMIT, work)
}

/// `within` for work that cannot block (a reader of bytes that are in memory): only the thread's CPU time is bounded. A wall bound on work
/// that is all CPU is the scheduler's and not the work's: a load of 100 on ten cores gives such a thread a tenth of a core, and work of five
/// seconds of CPU then takes most of the minute that `WALL_LIMIT` is. A call that can wait on something (a program, a socket) keeps
/// `within`, whose wall bound is for the input that blocks for ever.
pub fn within_cpu<T>(what: &str, times: u32, work: impl FnOnce() -> T) -> T {
    within_limits(what, LIMIT * times, Duration::MAX, work)
}

fn within_limits<T>(what: &str, cpu_limit: Duration, wall_limit: Duration, work: impl FnOnce() -> T) -> T {
    let cpu_begun = thread_cpu_time();
    let wall_begun = Instant::now();
    let out = work();
    let cpu_took = thread_cpu_time().saturating_sub(cpu_begun);
    let wall_took = wall_begun.elapsed();
    assert!(cpu_took < cpu_limit, "{what} took {cpu_took:?} of CPU time (wall {wall_took:?})");
    assert!(wall_took < wall_limit, "{what} took {wall_took:?} of wall time (CPU {cpu_took:?})");
    out
}

/// Some of an input, to say in a message: printable, cut short.
pub fn show(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut shown: String = text.chars().take(300).flat_map(char::escape_debug).collect();
    if text.chars().count() > 300 {
        shown.push_str(&format!("... ({} bytes in all)", bytes.len()));
    }
    shown
}

/// Gives `each` the corpus as it is, each entry cut at every byte (a frame that stops where a connection did), and then mutations
/// of its entries, the last quarter of them with text that is not ASCII put in, until `count` inputs were given. A panic in `each`, or an input that takes it longer than `LIMIT` of thread CPU
/// time (or `WALL_LIMIT` of wall time), fails the test with the input in the message. Measured by the thread's CPU clock so waiting
/// for the scheduler under load (a load of 100 gave 20.33 s of wall time on 2026-10-21) is not counted. What `each` asserts of the
/// parser's answer is its own business. Says how many it gave.
pub fn run(target: &str, corpus: &[Vec<u8>], count: usize, seed: u64, each: impl FnMut(&[u8])) -> usize {
    run_within(target, corpus, count, seed, LIMIT, WALL_LIMIT, each)
}

fn run_within(
    target: &str,
    corpus: &[Vec<u8>],
    count: usize,
    seed: u64,
    cpu_limit: Duration,
    wall_limit: Duration,
    mut each: impl FnMut(&[u8]),
) -> usize {
    let mut rng = Rng::new(seed);
    let (mut inputs, mut slowest) = (0, Duration::ZERO);
    let mut give = |input: &[u8], how: &str, inputs: &mut usize| {
        let cpu_begun = thread_cpu_time();
        let wall_begun = Instant::now();
        let outcome = catch_unwind(AssertUnwindSafe(|| each(input)));
        let cpu_took = thread_cpu_time().saturating_sub(cpu_begun);
        let wall_took = wall_begun.elapsed();
        *inputs += 1;
        slowest = slowest.max(cpu_took);
        if let Err(panic) = outcome {
            let said = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()))
                .unwrap_or_default();
            panic!("{target}: input #{inputs} ({how}, seed {seed:#x}) made it panic: {said}\n  input: {}", show(input));
        }
        assert!(
            cpu_took < cpu_limit,
            "{target}: input #{inputs} ({how}, seed {seed:#x}) took {cpu_took:?} of CPU time (wall {wall_took:?})\n  input: {}",
            show(input)
        );
        assert!(
            wall_took < wall_limit,
            "{target}: input #{inputs} ({how}, seed {seed:#x}) took {wall_took:?} of wall time (CPU {cpu_took:?})\n  input: {}",
            show(input)
        );
    };
    for entry in corpus {
        give(entry, "as it is", &mut inputs);
        for cut in 0..entry.len().min(2048) {
            give(&entry[..cut], "cut", &mut inputs);
        }
    }
    // The last quarter has whole letters that are not ASCII spliced in (`hostile::spliced`): a byte mutation almost never makes valid
    // text of a Russian name or a family of emoji, and that is what a slice of a `str` at a computed place cuts in two.
    let plain = count - count / 4;
    while inputs < count {
        let base = &corpus[rng.below(corpus.len())];
        let (input, how) = if inputs < plain { (mutate(&mut rng, base, corpus), "mutated") } else { (super::hostile::spliced(&mut rng, base), "hostile text") };
        give(&input, how, &mut inputs);
    }
    eprintln!("fuzz {target}: {inputs} inputs, slowest {slowest:?}");
    inputs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spin_cpu(target: Duration) {
        let begun = thread_cpu_time();
        let wall_deadline = Instant::now() + Duration::from_secs(30);
        let mut sum = 0u64;
        while thread_cpu_time().saturating_sub(begun) < target && Instant::now() < wall_deadline {
            for step in 0..1_000u64 {
                sum = sum.wrapping_add(std::hint::black_box(step));
            }
        }
        std::hint::black_box(sum);
    }

    #[test]
    fn a_stream_is_cut_into_pieces_that_add_up_to_it() {
        let mut rng = Rng::new(5);
        let bytes: Vec<u8> = (0..=255).collect();
        for _ in 0..200 {
            let parts = pieces(&mut rng, &bytes);
            assert!(!parts.is_empty() && parts.len() <= 5 + 1);
            assert_eq!(parts.concat(), bytes);
        }
        assert_eq!(pieces(&mut rng, b"").concat(), b"");
    }

    #[test]
    fn the_same_seed_gives_the_same_inputs_and_another_gives_others() {
        let corpus = vec![b"{\"a\":[1,2,3],\"b\":\"text\"}".to_vec(), b"\x1b]9;hello\x07".to_vec()];
        let make = |seed| {
            let mut rng = Rng::new(seed);
            (0..200).map(|n| mutate(&mut rng, &corpus[n % 2], &corpus)).collect::<Vec<_>>()
        };
        assert_eq!(make(7), make(7));
        assert_ne!(make(7), make(8));
    }

    #[test]
    fn the_mutations_change_things_and_stay_small() {
        let corpus = vec![b"{\"a\":[1,2,3],\"b\":\"text\"}".to_vec()];
        let mut rng = Rng::new(1);
        let mut changed = 0;
        for _ in 0..1000 {
            let out = mutate(&mut rng, &corpus[0], &corpus);
            changed += usize::from(out != corpus[0]);
            assert!(out.len() < 3 * 6100 + 100, "{}", out.len());
        }
        assert!(changed > 800, "{changed} of 1000 were changed");
    }

    #[test]
    fn a_run_cuts_every_corpus_entry_at_every_byte_and_counts_what_it_gave() {
        let corpus = vec![b"abcdef".to_vec(), b"xy".to_vec()];
        let mut seen = Vec::new();
        let inputs = run("selftest", &corpus, 50, 3, |input| seen.push(input.to_vec()));
        assert_eq!(inputs, 50);
        assert_eq!(&seen[..7], [&b"abcdef"[..], b"", b"a", b"ab", b"abc", b"abcd", b"abcde"]);
        assert_eq!(&seen[7..10], [&b"xy"[..], b"", b"x"]);
    }

    #[test]
    fn a_run_puts_text_that_is_not_ascii_into_its_last_quarter_and_not_into_the_first() {
        let corpus = vec![br#"{"name":"hello world","n":12}"#.to_vec()];
        let mut seen = Vec::new();
        let inputs = run("selftest", &corpus, 400, 5, |input| seen.push(input.to_vec()));
        assert_eq!(inputs, 400);
        let last = &seen[300..];
        let not_ascii = last.iter().filter(|input| !input.is_ascii()).count();
        let valid = last.iter().filter(|input| std::str::from_utf8(input).is_ok()).count();
        assert!(not_ascii >= 60, "{not_ascii} of the last 100 are not ASCII");
        assert!(valid >= 95, "{valid} of the last 100 are text: a piece is put where a letter ends");
    }

    #[test]
    #[should_panic(expected = "made it panic: boom")]
    fn a_panic_of_the_target_fails_the_run_and_names_the_input() {
        run("selftest", &[b"x".to_vec()], 3, 1, |_| panic!("boom"));
    }

    #[test]
    fn the_cpu_clock_of_a_thread_moves_in_steps_much_finer_than_a_millisecond_while_it_works_and_never_goes_back() {
        let begun = thread_cpu_time();
        let wall_deadline = Instant::now() + Duration::from_secs(5);
        let mut readings = vec![begun];
        let mut word = 1_u64;
        while readings.len() < 200 && Instant::now() < wall_deadline {
            for _ in 0..20_000 {
                word = std::hint::black_box(word.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1));
            }
            readings.push(thread_cpu_time());
        }
        std::hint::black_box(word);
        assert_eq!(readings.len(), 200, "the clock read {} times in five seconds of wall time: it is not the one of a thread that worked", readings.len());
        assert!(readings.windows(2).all(|pair| pair[0] <= pair[1]), "a clock of CPU time goes back: {readings:?}");
        let mut distinct = readings.clone();
        distinct.dedup();
        assert!(distinct.len() >= 50, "the readings of 200 short pieces of work have {} values: the clock moves in coarse steps, or not at all", distinct.len());
    }

    #[test]
    fn a_busy_loop_over_the_cpu_bound_is_refused_with_its_input_while_one_under_it_and_a_sleep_are_not() {
        // A busy loop a little under the CPU bound passes.
        let given = run_within("selftest", &[b"".to_vec()], 1, 1, Duration::from_millis(60), WALL_LIMIT, |_| {
            spin_cpu(Duration::from_millis(10));
        });
        assert_eq!(given, 1);
        assert_eq!(
            within_limits("under-cpu-within", Duration::from_millis(60), WALL_LIMIT, || {
                spin_cpu(Duration::from_millis(10));
                42
            }),
            42
        );

        // A busy loop over the CPU bound is refused and names the input.
        let cpu_bound = Duration::from_millis(30);
        let err = catch_unwind(|| {
            run_within("selftest", &[b"over-cpu-bound".to_vec()], 1, 1, cpu_bound, WALL_LIMIT, |_| {
                spin_cpu(Duration::from_millis(45));
            });
        })
        .expect_err("a busy loop over the CPU bound must be refused");
        let said = err.downcast_ref::<String>().map(String::as_str).unwrap_or_default();
        assert!(
            said.contains("selftest: input #1 (as it is, seed 0x1) took ")
                && said.contains("of CPU time")
                && said.contains("input: over-cpu-bound"),
            "unexpected panic message: {said}"
        );

        // A sleeping input is NOT refused by the CPU bound even when its wall sleep exceeds the CPU bound.
        let given = run_within("selftest", &[b"".to_vec()], 1, 1, Duration::from_millis(20), WALL_LIMIT, |_| {
            std::thread::sleep(Duration::from_millis(45));
        });
        assert_eq!(given, 1);

        // Work that is bounded by the CPU only is not refused for the time that it waited, however long, and is for the time that it worked.
        assert_eq!(within_limits("a wait", Duration::from_millis(60), Duration::MAX, || {
            std::thread::sleep(Duration::from_millis(90));
            7
        }), 7);
        assert_eq!(within_cpu("quick work", 2, || 5), 5);
        let err = catch_unwind(|| within_limits("slow work", Duration::from_millis(30), Duration::MAX, || spin_cpu(Duration::from_millis(45))))
            .expect_err("work over the CPU bound is refused whatever the wall bound is");
        assert!(err.downcast_ref::<String>().is_some_and(|said| said.contains("slow work took ") && said.contains("of CPU time")), "{err:?}");

        // The second (wall-clock) bound catches an input that sleeps at or over the wall limit.
        let wall_bound = Duration::from_millis(40);
        let err = catch_unwind(|| {
            run_within("selftest", &[b"over-wall-bound".to_vec()], 1, 1, LIMIT, wall_bound, |_| {
                std::thread::sleep(wall_bound);
            });
        })
        .expect_err("an input sleeping for the wall bound must be refused");
        let said = err.downcast_ref::<String>().map(String::as_str).unwrap_or_default();
        assert!(
            said.contains("selftest: input #1 (as it is, seed 0x1) took ")
                && said.contains("of wall time")
                && said.contains("input: over-wall-bound"),
            "unexpected panic message: {said}"
        );
    }
}
