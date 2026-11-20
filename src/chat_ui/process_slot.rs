//! A value that the window sets and every thread of the program reads: the scenes of the plugins that are on (`backdrops::set_scenes`) and the setting `thread_background`
//! (`glyph_field::set_background`). The program keeps each in a `static` slot; a test has one for each thread, as the settings of a window do, so each of those holds a `Slot` too and a test
//! that sets and reads the value runs the very `set` and `get` that the program does, with only the way to the slot (a `static` or a thread's own) different (b3012: the body of the program
//! used to be another one, a lock that no test compiled).

use std::sync::RwLock;

/// One value behind a lock.
pub(crate) struct Slot<T>(RwLock<T>);

impl<T> Slot<T> {
    pub(crate) const fn new(value: T) -> Self {
        Slot(RwLock::new(value))
    }
}

impl<T: Clone + Default> Slot<T> {
    /// Puts `value` where every thread reads it. A lock that a thread poisoned (it died while it held it) is left as it is: the window goes on with what it has.
    pub(crate) fn set(&self, value: T) {
        if let Ok(mut held) = self.0.write() {
            *held = value;
        }
    }

    /// What was put last, or the default where nothing was or the lock was poisoned.
    pub(crate) fn get(&self) -> T {
        self.0.read().map(|held| held.clone()).unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "process_slot_tests.rs"]
mod tests;
