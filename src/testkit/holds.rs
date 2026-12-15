//! Tests only: how long the window's thread is held, timed, and the table that says it.
//!
//! A hold is one stretch of work that the thread does without going back to its loop: what an event that the window is told costs to take in, the tasks that run between two frames, a
//! frame, the handler of a wheel, a drag or a key. A table row says the longest hold of a thing that a person does, all of its holds together, and what the program holds after it.
//! Nothing is asserted from a time (the machine and its load decide it): the tools that use this make rows only when `CURSIO_BIG_TSV` names the file that the rows are added to, so a test
//! run does not pay for them.
//!
//! Each piece of work that is timed has a number (the first is 0), and a row says the number of its longest piece. A second run of the same case does the same pieces in the same order, so
//! `CURSIO_BIG_SAMPLE_CALLS=12,40` makes it stop before pieces 12 and 40 and wait for the file that `CURSIO_BIG_GO` names, so that a sampler can be attached to the thread first.

use crate::testkit::alloc::Asked;
use std::io::Write as _;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// How many pieces of work were timed so far in this program: the number of the next piece.
static PIECES: AtomicUsize = AtomicUsize::new(0);

/// What the program holds in memory now, in bytes (the resident size the system tells); 0 where it cannot be told.
pub fn resident() -> u64 {
    crate::project::proc_stat_of(std::process::id(), 0).map_or(0, |stat| stat.rss_bytes)
}

/// Whether a table is asked for.
pub fn asked() -> bool {
    std::env::var_os("CURSIO_BIG_TSV").is_some()
}

/// The size of a case, in the unit of the case: what the variable `name` says, or else `standard`.
pub fn size_of(name: &str, standard: usize) -> usize {
    std::env::var(name).ok().and_then(|text| text.trim().parse().ok()).unwrap_or(standard)
}

/// Milliseconds since `since`.
pub fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

/// The numbers of the pieces that a stack is wanted of.
fn wanted() -> &'static [usize] {
    static WANTED: OnceLock<Vec<usize>> = OnceLock::new();
    WANTED.get_or_init(|| std::env::var("CURSIO_BIG_SAMPLE_CALLS").map(|text| text.split(',').filter_map(|part| part.trim().parse().ok()).collect()).unwrap_or_default())
}

/// Before piece `number` is done, when its stack is wanted: the program says so on its error output and waits for the file that `CURSIO_BIG_GO` names to be there. No wait is longer than a minute.
fn wait_for_the_sampler(number: usize) {
    if !wanted().contains(&number) {
        return;
    }
    let Some(go) = std::env::var_os("CURSIO_BIG_GO").map(std::path::PathBuf::from) else { return };
    eprintln!("SAMPLE_NOW\t{}\t{number}", std::process::id());
    for _ in 0..3000 {
        if go.exists() {
            let _ = std::fs::remove_file(&go);
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The holds of one thing that a person does: how many pieces of work it was, the longest of them (and its number), all of them together, and what they asked the allocator for
/// (a count that is the same on every machine and in every build, which a clock is not).
#[derive(Clone, Copy, Debug, Default)]
pub struct Holds {
    pub pieces: usize,
    pub longest: f64,
    pub longest_piece: usize,
    pub together: f64,
    pub asked: Asked,
}

impl Holds {
    /// Keeps that piece `number` took `took` milliseconds and asked the allocator for `asked`.
    fn keep(&mut self, number: usize, took: f64, asked: Asked) {
        self.pieces += 1;
        if took >= self.longest {
            self.longest = took;
            self.longest_piece = number;
        }
        self.together += took;
        self.asked.bytes += asked.bytes;
        self.asked.requests += asked.requests;
    }

    /// Runs `work` as one piece, and keeps how long it took.
    pub fn time<R>(&mut self, work: impl FnOnce() -> R) -> R {
        let number = PIECES.fetch_add(1, Ordering::Relaxed);
        wait_for_the_sampler(number);
        let began = Instant::now();
        let (done, asked) = crate::testkit::alloc::asked_in(work);
        self.keep(number, ms(began), asked);
        done
    }

    /// The holds of two kinds of piece that make one thing, as one: the longest of either, and the sum.
    pub fn with(self, other: Holds) -> Holds {
        let (longest, longest_piece) = if other.longest > self.longest { (other.longest, other.longest_piece) } else { (self.longest, self.longest_piece) };
        let asked = Asked { bytes: self.asked.bytes + other.asked.bytes, requests: self.asked.requests + other.asked.requests };
        Holds { pieces: self.pieces.max(other.pieces), longest, longest_piece, together: self.together + other.together, asked }
    }
}

/// The table of one case: a row for each thing that a person does, with what the program holds after it.
pub struct Table {
    case: String,
    held_at_start: isize,
}

impl Table {
    pub fn new(case: &str) -> Table {
        Table { case: case.to_string(), held_at_start: crate::testkit::alloc::held_now() }
    }

    fn write(&self, line: &str) {
        eprintln!("{line}");
        if let Some(path) = std::env::var_os("CURSIO_BIG_TSV") {
            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).expect("the table can be written");
            writeln!(file, "{line}").expect("the table can be written");
        }
    }

    /// A row: the case, what was done, the pieces of work, the longest hold and all the holds in milliseconds, what this thread holds since the table began and what the program holds, in
    /// megabytes, the number of the longest piece, and how many requests the allocator was asked for and how many megabytes.
    pub fn put(&self, what: &str, holds: Holds) {
        let held = (crate::testkit::alloc::held_now() - self.held_at_start) as f64 / (1024.0 * 1024.0);
        self.write(&format!(
            "{}\t{what}\t{}\t{:.1}\t{:.1}\t{held:.1}\t{:.0}\t{}\t{}\t{:.1}",
            self.case,
            holds.pieces,
            holds.longest,
            holds.together,
            resident() as f64 / (1024.0 * 1024.0),
            holds.longest_piece,
            holds.asked.requests,
            holds.asked.bytes as f64 / (1024.0 * 1024.0)
        ));
    }

    /// A fact of the case that is no hold: how many rows, how many bytes.
    pub fn note(&self, what: &str, value: impl std::fmt::Display) {
        self.write(&format!("{}\t# {what}\t{value}", self.case));
    }
}
