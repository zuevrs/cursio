//! Reads that may stand still. A folder on a mount that does not answer holds the thread that asks for it, and while that thread is the window's own the window draws nothing, takes no key and cannot
//! be closed. So what a window shows of a folder is read on another thread (`off_the_window`), shown when it arrives, and let go of with whatever asked for it: the code that asks keeps the task it
//! spawns in a field of its own, and a list that goes away or a text that was left behind drops the task, so that what the read finds then lands on nothing.

use gpui_kit::BackgroundExecutor;

/// `read`, run on a thread of the background executor, and what it gives back when it ends; it may never end, and the window is not waiting on it.
pub(crate) async fn off_the_window<T: Send + 'static>(executor: &BackgroundExecutor, read: impl FnOnce() -> T + Send + 'static) -> T {
    #[cfg(test)]
    if stood::holds() {
        stood::note_ask();
        return std::future::pending::<T>().await;
    }
    executor.spawn(async move { read() }).await
}

/// A reader that never returns, for the test of a window that asks for one. The test platform runs a background task on the thread of the test, so a reader that really blocked would hold the test
/// and not show the window: here the read is not run and does not end, which is what the window sees of a mount that does not answer.
#[cfg(test)]
pub(crate) mod stood {
    use std::cell::Cell;

    thread_local! {
        static HELD: Cell<u32> = const { Cell::new(0) };
        static ASKED: Cell<u32> = const { Cell::new(0) };
    }

    /// A read was asked for while the reads stood still.
    pub(crate) fn note_ask() {
        ASKED.with(|asked| asked.set(asked.get() + 1));
    }

    /// How many reads were asked for, on this thread, while the reads stood still: a window that asks again is one read more.
    pub(crate) fn asked() -> u32 {
        ASKED.with(Cell::get)
    }

    /// Whether the reads that are asked for now stand still.
    pub(crate) fn holds() -> bool {
        HELD.with(|held| held.get() > 0)
    }

    /// Every read asked for through `off_the_window` on this thread from now on stands still, until the value that is given back is dropped.
    #[must_use]
    pub(crate) fn hold() -> Hold {
        HELD.with(|held| held.set(held.get() + 1));
        Hold(())
    }

    pub(crate) struct Hold(());

    impl Drop for Hold {
        fn drop(&mut self) {
            HELD.with(|held| held.set(held.get().saturating_sub(1)));
        }
    }
}
