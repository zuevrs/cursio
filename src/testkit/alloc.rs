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
        }
        block
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let block = unsafe { System.alloc_zeroed(layout) };
        if !block.is_null() {
            hold(layout.size() as isize);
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
        }
        moved
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// What `work` gave, and the most that it held at once above what this thread held when it began, in bytes.
pub fn peak_of<T>(work: impl FnOnce() -> T) -> (T, usize) {
    let began = HELD.with(Cell::get);
    MOST.with(|most| most.set(began));
    let out = work();
    let most = MOST.with(Cell::get);
    (out, (most - began).max(0) as usize)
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
