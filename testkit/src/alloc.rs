//! Tests only: the most memory a piece of work held at once, counted for the thread that ran it.
//!
//! A reader of another program's file may not hold more than a few times what it was given (the audit `night_hostile_sessions`, rule
//! b), and a test can say so only with a number. This is the allocator of the test program: every request goes to the system's, and
//! what is asked and what is given back is added to two counters of the thread that asked, so that the tests that run at the same time
//! on other threads are not counted in each other's. `peak_of` runs the work and says the most that was held above what was held
//! before it began. A block that is freed by another thread is taken off that thread's count, so only work that stays on its own
//! thread is measured (the readers are).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    /// What this thread asked for and has not given back (a plain slot with nothing to drop, so that the allocator may use it at any time).
    static HELD: Cell<isize> = const { Cell::new(0) };
    /// The most `HELD` was since `peak_of` began.
    static MOST: Cell<isize> = const { Cell::new(0) };
    /// Everything this thread has asked for, whether it gave it back or not: the sum of the sizes of its requests (`asked_by` takes the difference).
    static ASKED: Cell<u64> = const { Cell::new(0) };
    /// How many requests this thread has made, of any size (`asked_in` takes the difference).
    static REQUESTS: Cell<u64> = const { Cell::new(0) };
    /// The sizes of the requests of half a megabyte and more that this thread made, in a ring, and how many there were (`big_asked_in`).
    static BIG: [Cell<usize>; BIG_KEPT] = const { [const { Cell::new(0) }; BIG_KEPT] };
    static BIG_COUNT: Cell<usize> = const { Cell::new(0) };
    /// The part of the work that this thread is in (`phase`, `switch`).
    static IN: Cell<u8> = const { Cell::new(0) };
    /// What each part has asked for, as its bytes and the number of its requests (`asked_by_phase` takes the difference).
    static BY_PHASE: [Cell<(u64, u64)>; PHASES] = const { [const { Cell::new((0, 0)) }; PHASES] };
}

/// How many sizes of big requests are kept (the last ones: a ring), and from which size a request is big: a copy of a text, or a text that grew, and not of a line.
const BIG_KEPT: usize = 64;
const BIG_FROM: usize = 512 * 1024;

fn ask(size: usize) {
    if size >= BIG_FROM {
        BIG_COUNT.with(|count| {
            BIG.with(|big| big[count.get() % BIG_KEPT].set(size));
            count.set(count.get() + 1);
        });
    }
    ASKED.with(|asked| asked.set(asked.get().wrapping_add(size as u64)));
    REQUESTS.with(|requests| requests.set(requests.get().wrapping_add(1)));
    let at = IN.with(Cell::get) as usize;
    BY_PHASE.with(|by| {
        let (bytes, requests) = by[at].get();
        by[at].set((bytes.wrapping_add(size as u64), requests.wrapping_add(1)));
    });
}

fn hold(by: isize) {
    let now = HELD.with(|held| {
        let now = held.get().wrapping_add(by);
        held.set(now);
        now
    });
    MOST.with(|most| {
        if now > most.get() {
            most.set(now);
        }
    });
}

// SAFETY: every request is passed on as it came, to the allocator that the program would have had without this one; the counters are
// plain numbers of the thread and are never read as pointers.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let block = unsafe { System.alloc(layout) };
        if !block.is_null() {
            hold(layout.size() as isize);
            ask(layout.size());
        }
        block
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let block = unsafe { System.alloc_zeroed(layout) };
        if !block.is_null() {
            hold(layout.size() as isize);
            ask(layout.size());
        }
        block
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        unsafe { System.dealloc(block, layout) };
        hold(-(layout.size() as isize));
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let moved = unsafe { System.realloc(block, layout, new_size) };
        if !moved.is_null() {
            hold(new_size as isize - layout.size() as isize);
            // A block that grows may have been moved, and a move is a copy: it is counted for all of its new size.
            ask(new_size);
        }
        moved
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// What this thread holds now, in bytes: what it has asked the allocator for and not given back. A difference of two readings is what the work between them kept.
pub fn held_now() -> isize {
    HELD.with(Cell::get)
}

/// What `work` gave, and the most that it held at once above what this thread held when it began, in bytes.
pub fn peak_of<T>(work: impl FnOnce() -> T) -> (T, usize) {
    let began = HELD.with(Cell::get);
    MOST.with(|most| most.set(began));
    let out = work();
    let most = MOST.with(Cell::get);
    (out, (most - began).max(0) as usize)
}

/// What `work` gave, and how many bytes it ASKED the allocator for in all, whether or not it gave them back, counted for the thread that ran it. A copy of
/// a text is a request of its size, so this is the count of what a piece of work copies: the same on every machine, which a clock is not (a copy of six
/// megabytes costs what the memory of the machine costs it at that moment, and the page faults of a swap are counted as the thread's own CPU time).
pub fn asked_by<T>(work: impl FnOnce() -> T) -> (T, u64) {
    let began = ASKED.with(Cell::get);
    let out = work();
    (out, ASKED.with(Cell::get).wrapping_sub(began))
}

/// What `work` gave, and the sizes of the requests of half a megabyte and more that it made, in order (the last `BIG_KEPT` of them): the copies of a text and the growth of one, which a count
/// of all requests hides among the small ones.
pub fn big_asked_in<T>(work: impl FnOnce() -> T) -> (T, Vec<usize>) {
    let began = BIG_COUNT.with(Cell::get);
    let out = work();
    let ended = BIG_COUNT.with(Cell::get);
    let sizes = BIG.with(|big| (began.max(ended.saturating_sub(BIG_KEPT))..ended).map(|at| big[at % BIG_KEPT].get()).collect());
    (out, sizes)
}

/// What a piece of work asked of the allocator: the bytes (`asked_by`) and how many requests made them, so that a thousand small strings and one large one are told apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub bytes: u64,
    pub requests: u64,
}

/// What `work` gave, and what it asked the allocator for, counted for the thread that ran it. A copy of every row of a Thread is a request for each row, so this is the count of
/// what a pass over a Thread copies, whatever the machine.
pub fn asked_in<T>(work: impl FnOnce() -> T) -> (T, Asked) {
    let (bytes_began, requests_began) = (ASKED.with(Cell::get), REQUESTS.with(Cell::get));
    let out = work();
    let asked = Asked { bytes: ASKED.with(Cell::get).wrapping_sub(bytes_began), requests: REQUESTS.with(Cell::get).wrapping_sub(requests_began) };
    (out, asked)
}

/// The parts of the window's work that a test counts one by one. The code that a test runs says which part it is in (a line that only a test build has: `phase` for the whole of a
/// function, `switch` from one part of it to the next), and what is asked of the allocator is counted for the part that is current: a count of the whole says that a step costs
/// more with a long Thread, and the counts of its parts say where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Everything that no part says: laying out and painting what was drawn, the list, the test's own work.
    Elsewhere,
    /// The Thread's log taking an event in.
    Apply,
    /// The list being told what changed (`ChatView::sync`) apart from the parts below.
    Sync,
    /// The tree of calls.
    Tree,
    /// How each item is set in the list.
    Slots,
    /// The signatures of the rows.
    Signs,
    /// The rows that are made and put to the list.
    Rows,
    /// What the window does after each notice of the Thread, that is not the list.
    Follows,
    /// The Thread's own draw.
    Frame,
}

/// How many parts there are.
pub const PHASES: usize = 9;

impl Phase {
    pub const ALL: [Phase; PHASES] = [Phase::Elsewhere, Phase::Apply, Phase::Sync, Phase::Tree, Phase::Slots, Phase::Signs, Phase::Rows, Phase::Follows, Phase::Frame];

    pub fn name(self) -> &'static str {
        match self {
            Phase::Elsewhere => "elsewhere",
            Phase::Apply => "apply",
            Phase::Sync => "sync",
            Phase::Tree => "tree",
            Phase::Slots => "slots",
            Phase::Signs => "signs",
            Phase::Rows => "rows",
            Phase::Follows => "follows",
            Phase::Frame => "frame",
        }
    }
}

/// What a function was in before it said which part it is in, put back when it ends (`phase`).
pub struct InPhase(u8);

impl Drop for InPhase {
    fn drop(&mut self) {
        IN.with(|now| now.set(self.0));
    }
}

/// The rest of the function, until the guard goes, is `part`.
pub fn phase(part: Phase) -> InPhase {
    InPhase(IN.with(|now| now.replace(part as u8)))
}

/// From here, up to the next `switch` or the end of the function that said `phase`, is `part`.
pub fn switch(part: Phase) {
    IN.with(|now| now.set(part as u8));
}

/// What `work` gave, and what each part of it asked of the allocator (`Phase::ALL` is their order), counted for the thread that ran it.
pub fn asked_by_phase<T>(work: impl FnOnce() -> T) -> (T, [Asked; PHASES]) {
    let began: [(u64, u64); PHASES] = BY_PHASE.with(|by| std::array::from_fn(|at| by[at].get()));
    let out = work();
    let asked = BY_PHASE.with(|by| {
        std::array::from_fn(|at| {
            let (bytes, requests) = by[at].get();
            Asked { bytes: bytes.wrapping_sub(began[at].0), requests: requests.wrapping_sub(began[at].1) }
        })
    });
    (out, asked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_piece_of_work_holds_at_its_most_is_told_and_what_it_gave_back_is_not_counted_twice() {
        let ((), held) = peak_of(|| {
            let big = vec![1_u8; 5 << 20];
            assert_eq!(big.iter().map(|byte| u64::from(*byte)).sum::<u64>(), 5 << 20);
        });
        assert!((5 << 20..6 << 20).contains(&held), "{held}");
        // A second piece of work begins from what is held then: the block above is gone and does not count.
        let (kept, held) = peak_of(|| vec![0_u8; 1 << 20]);
        assert!((1 << 20..2 << 20).contains(&held), "{held}");
        assert_eq!(kept.len(), 1 << 20);
        let ((), nothing) = peak_of(|| ());
        assert_eq!(nothing, 0);
    }

    #[test]
    fn what_a_piece_of_work_asked_for_is_counted_whether_or_not_it_gave_it_back_and_for_its_own_thread_only() {
        let (sizes, asked) = asked_by(|| (0..10).map(|n| vec![n as u8; 1 << 20]).map(|copy| copy.len()).sum::<usize>());
        assert_eq!(sizes, 10 << 20);
        assert!((10 << 20..11 << 20).contains(&(asked as usize)), "{asked}");
        let ((), nothing) = asked_by(|| ());
        assert_eq!(nothing, 0);
        // A string that grows is asked for again at each size that it grows to, and a thread that does the same beside it is not in the count.
        let other = std::thread::spawn(|| vec![0_u8; 8 << 20].len());
        let (grown, asked) = asked_by(|| {
            let mut text = String::new();
            for _ in 0..1_000 {
                text.push_str("0123456789");
            }
            text.len()
        });
        assert_eq!(grown, 10_000);
        assert!((10_000..100_000).contains(&(asked as usize)), "{asked}");
        assert_eq!(other.join().unwrap(), 8 << 20);
    }

    #[test]
    fn what_a_part_asks_for_is_counted_for_that_part_and_the_part_before_comes_back_when_it_ends() {
        let ((), parts) = asked_by_phase(|| {
            let _in = phase(Phase::Sync);
            let one = vec![0_u8; 1 << 20];
            {
                let _in = phase(Phase::Tree);
                let two = vec![0_u8; 2 << 20];
                assert_eq!(one.len() + two.len(), 3 << 20);
            }
            let three = vec![0_u8; 4 << 20];
            switch(Phase::Slots);
            let four = vec![0_u8; 8 << 20];
            assert_eq!(three.len() + four.len(), 12 << 20);
        });
        let bytes = |part: Phase| parts[part as usize].bytes as usize;
        assert!((5 << 20..6 << 20).contains(&bytes(Phase::Sync)), "{parts:?}");
        assert!((2 << 20..3 << 20).contains(&bytes(Phase::Tree)), "{parts:?}");
        assert!((8 << 20..9 << 20).contains(&bytes(Phase::Slots)), "{parts:?}");
        assert!(bytes(Phase::Elsewhere) < 1 << 20, "what ends a part is not counted for the next: {parts:?}");
        assert!(parts[Phase::Sync as usize].requests >= 2, "{parts:?}");
        // The work that follows is not in any part.
        let ((), after) = asked_by_phase(|| drop(std::hint::black_box(vec![0_u8; 1 << 20])));
        assert_eq!(after[Phase::Sync as usize], Asked::default());
        assert!(after[Phase::Elsewhere as usize].bytes >= 1 << 20, "{after:?}");
    }

    #[test]
    fn the_threads_of_other_tests_are_not_in_the_count() {
        let other = std::thread::spawn(|| {
            let held: Vec<Vec<u8>> = (0..64).map(|_| vec![0_u8; 1 << 20]).collect();
            std::thread::sleep(std::time::Duration::from_millis(50));
            held.len()
        });
        let ((), held) = peak_of(|| std::thread::sleep(std::time::Duration::from_millis(20)));
        assert!(held < 1 << 20, "{held}");
        assert_eq!(other.join().unwrap(), 64);
    }
}
