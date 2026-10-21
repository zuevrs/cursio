//! A small deterministic mutator for the tests that feed a parser what a stranger might write: bit flips, cuts at every byte,
//! chunks repeated, dropped and swapped, numbers too big for what reads them, the bytes that begin or end things in a terminal
//! or in JSON (NUL, ESC, BEL, ST), invalid UTF-8, a long run of one byte. No crate, no clock, no file: an xorshift with a seed
//! of its own for each test, so a failure is the same on every machine and the input that did it is in the message.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

/// How many inputs each target is given (the cuts of the corpus count among them).
pub const INPUTS: usize = 20_000;

/// The longest that one input may take a parser. Five seconds is a hang or a quadratic, which is what this is for: 200 ms was one
/// input of the 20,000 of a target on a Mac that had other builds going, and a load of 100 stretched one input to 1.1 s on
/// 2026-10-21.
pub const LIMIT: Duration = Duration::from_secs(5);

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

/// Runs `work` and fails when it took longer than `LIMIT` times `times` (the big inputs, which are one input of a size that
/// is many of the others), saying what it was.
pub fn within<T>(what: &str, times: u32, work: impl FnOnce() -> T) -> T {
    let begun = Instant::now();
    let out = work();
    let took = begun.elapsed();
    assert!(took < LIMIT * times, "{what} took {took:?}");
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
/// of its entries, until `count` inputs were given. A panic in `each`, or an input that takes it longer than `LIMIT`, fails the
/// test with the input in the message. What `each` asserts of the parser's answer is its own business. Says how many it gave.
pub fn run(target: &str, corpus: &[Vec<u8>], count: usize, seed: u64, each: impl FnMut(&[u8])) -> usize {
    run_within(target, corpus, count, seed, LIMIT, each)
}

fn run_within(target: &str, corpus: &[Vec<u8>], count: usize, seed: u64, limit: Duration, mut each: impl FnMut(&[u8])) -> usize {
    let mut rng = Rng::new(seed);
    let (mut inputs, mut slowest) = (0, Duration::ZERO);
    let mut give = |input: &[u8], how: &str, inputs: &mut usize| {
        let begun = Instant::now();
        let outcome = catch_unwind(AssertUnwindSafe(|| each(input)));
        let took = begun.elapsed();
        *inputs += 1;
        slowest = slowest.max(took);
        if let Err(panic) = outcome {
            let said = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()))
                .unwrap_or_default();
            panic!("{target}: input #{inputs} ({how}, seed {seed:#x}) made it panic: {said}\n  input: {}", show(input));
        }
        assert!(took < limit, "{target}: input #{inputs} ({how}, seed {seed:#x}) took {took:?}\n  input: {}", show(input));
    };
    for entry in corpus {
        give(entry, "as it is", &mut inputs);
        for cut in 0..entry.len().min(2048) {
            give(&entry[..cut], "cut", &mut inputs);
        }
    }
    while inputs < count {
        let base = &corpus[rng.below(corpus.len())];
        let input = mutate(&mut rng, base, corpus);
        give(&input, "mutated", &mut inputs);
    }
    eprintln!("fuzz {target}: {inputs} inputs, slowest {slowest:?}");
    inputs
}

#[cfg(test)]
mod tests {
    use super::*;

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
    #[should_panic(expected = "made it panic: boom")]
    fn a_panic_of_the_target_fails_the_run_and_names_the_input() {
        run("selftest", &[b"x".to_vec()], 3, 1, |_| panic!("boom"));
    }

    #[test]
    fn a_sleeping_input_at_or_over_the_bound_fails_the_run_and_names_the_input() {
        let bound = Duration::from_millis(50);
        let given = run_within("selftest", &[b"ok".to_vec()], 3, 1, Duration::from_secs(1), |_| {
            std::thread::sleep(Duration::from_millis(5));
        });
        assert_eq!(given, 3);

        let err = catch_unwind(|| {
            run_within("selftest", &[b"over-bound".to_vec()], 1, 1, bound, |_| {
                std::thread::sleep(bound);
            });
        })
        .expect_err("an input sleeping for the bound must be refused");
        let said = err.downcast_ref::<String>().map(String::as_str).unwrap_or_default();
        assert!(
            said.contains("selftest: input #1 (as it is, seed 0x1) took ") && said.contains("input: over-bound"),
            "unexpected panic message: {said}"
        );
    }
}
