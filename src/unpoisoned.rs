//! Taking a lock that another thread's panic has poisoned.
//!
//! A `Mutex` or an `RwLock` is poisoned when a thread panics while it holds the lock, and `lock().unwrap()` then makes every thread that comes to it afterwards panic too: one fault in
//! a worker would end the window. The locks that these calls are for hold plain state (a few fields, a map of answers, a list that is whole after each statement), which a panic in
//! the middle of a statement does not leave in a shape that another thread cannot read, so the next thread takes what is there and goes on; the panic itself is told once, by the hook of
//! the window's log.
//!
//! Not for a lock whose data is written in several steps that must all be made (a table and the counts that go with it, a list and the file that mirrors it): a panic between two steps
//! leaves it in a shape that no reader may trust. A reader of that kind asks `lock()` and looks at the `Err`, or `is_poisoned`, and says that the writer did not finish.

use std::sync::{Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// A `Mutex` that is taken also when a thread that held it panicked.
pub(crate) trait Locked<T> {
    /// The guard of the lock, with whatever the thread that panicked left in it.
    fn locked(&self) -> MutexGuard<'_, T>;
}

impl<T> Locked<T> for Mutex<T> {
    fn locked(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An `RwLock` that is read and written also when a thread that held it panicked.
pub(crate) trait Shared<T> {
    /// The guard of a read, with whatever the thread that panicked left in the lock.
    fn reading(&self) -> RwLockReadGuard<'_, T>;
    /// The guard of a write, with whatever the thread that panicked left in the lock.
    fn writing(&self) -> RwLockWriteGuard<'_, T>;
}

impl<T> Shared<T> for RwLock<T> {
    fn reading(&self) -> RwLockReadGuard<'_, T> {
        self.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn writing(&self) -> RwLockWriteGuard<'_, T> {
        self.write().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::AssertUnwindSafe;

    #[test]
    fn a_mutex_that_a_panic_poisoned_is_taken_with_what_the_panic_left_in_it() {
        let lock = Mutex::new(7_u32);
        let died = crate::window_log::catch_quietly(AssertUnwindSafe(|| {
            let mut held = lock.locked();
            *held = 8;
            panic!("the thread dies with the lock in its hand");
        }));
        assert!(died.is_err(), "the closure panicked");
        assert!(lock.lock().is_err(), "the std way to the lock is closed after the panic");
        assert_eq!(*lock.locked(), 8, "what the thread wrote before it died is there");
        *lock.locked() = 9;
        assert_eq!(*lock.locked(), 9, "and the lock is written to as it was before");
    }

    #[test]
    fn an_rwlock_that_a_panic_poisoned_is_read_and_written_all_the_same() {
        let lock = RwLock::new(vec![1_u8, 2]);
        let died = crate::window_log::catch_quietly(AssertUnwindSafe(|| {
            lock.writing().push(3);
            let _held = lock.writing();
            panic!("the thread dies with the lock in its hand");
        }));
        assert!(died.is_err(), "the closure panicked");
        assert!(lock.read().is_err(), "the std way to read the lock is closed after the panic");
        assert!(lock.write().is_err(), "and so is the way to write it");
        assert_eq!(*lock.reading(), vec![1, 2, 3]);
        lock.writing().clear();
        assert!(lock.reading().is_empty());
    }

    #[test]
    fn a_lock_that_no_panic_touched_is_taken_as_any_lock() {
        let lock = Mutex::new(String::from("a"));
        lock.locked().push('b');
        assert_eq!(*lock.locked(), "ab");
        assert!(!lock.is_poisoned());
        let shared = RwLock::new(1_u8);
        *shared.writing() += 1;
        assert_eq!(*shared.reading(), 2);
        assert!(!shared.is_poisoned());
    }
}
