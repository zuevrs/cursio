//! The threads that the server starts for a pane and for a key, by name, so that a start that fails can be told and a test can have one refused. A thread can fail to be made (the system has no
//! more of them for this program, or no memory to give one): `Builder::spawn` says so with an error, and `std::thread::spawn` turns it into a panic of the thread that asked. A caller that
//! has something to take back or someone to answer asks here, as it would ask the builder, and gets the error.

use std::sync::{Arc, Mutex, PoisonError};

/// A thread that is called `name` and is not started yet.
pub struct Named(String);

/// The answer to a call, which is given once and by whichever of two gets to it: the thread that does the work gives it when the work is done, and the caller that could not make that thread
/// gives it with what went wrong. A closure that is handed to a thread that cannot be made goes with the failed start, so a call that answered from inside it was never answered.
#[derive(Clone)]
pub(super) struct Answer(Arc<Mutex<Option<Pending>>>);

/// What gives the answer once it is known.
type Pending = Box<dyn FnOnce(Result<(), String>) + Send>;

impl Answer {
    pub(super) fn new(done: impl FnOnce(Result<(), String>) + Send + 'static) -> Answer {
        Answer(Arc::new(Mutex::new(Some(Box::new(done)))))
    }

    /// Gives the answer, if no one has given it yet. It is given after the hold on it is let go of, so that what it does may ask for this answer again.
    pub(super) fn give(&self, result: Result<(), String>) {
        let done = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(done) = done {
            done(result);
        }
    }
}

/// A thread called `name`, to be started with `spawn`: the builder of the standard library with its name, and the one place where a test can refuse a start.
pub fn named(name: String) -> Named {
    Named(name)
}

/// What a thread holds for the whole of its work when a flag was set before it began to say that a thread is at the work: `undo` is run if the thread ends by a panic, which skips the
/// clearing that the end of the work does, and a flag that stayed set would keep every later look from starting a thread of its own. A thread that ends in the usual way has cleared the flag.
pub struct OnPanic<F: FnMut()>(F);

pub fn on_panic<F: FnMut()>(undo: F) -> OnPanic<F> {
    OnPanic(undo)
}

impl<F: FnMut()> Drop for OnPanic<F> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            (self.0)();
        }
    }
}

impl Named {
    /// Starts the thread that runs `work`. The error is the system's own, and `io_words::why` says it in words.
    pub fn spawn(self, work: impl FnOnce() + Send + 'static) -> std::io::Result<std::thread::JoinHandle<()>> {
        #[cfg(any(test, test_support))]
        if is_refused(&self.0) {
            return Err(std::io::Error::new(std::io::ErrorKind::OutOfMemory, "the system has no thread to give"));
        }
        std::thread::Builder::new().name(self.0).spawn(work)
    }
}

#[cfg(any(test, test_support))]
thread_local! {
    /// What a test has refused: the threads whose name has one of these in it, for the thread of the test only (the starts that other tests make are not its business).
    static REFUSED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(any(test, test_support))]
fn is_refused(name: &str) -> bool {
    REFUSED.with(|parts| parts.borrow().iter().any(|part| name.contains(part.as_str())))
}

/// Refuses the start of every thread whose name has `part` in it, that this thread of the test makes, until the returned guard is dropped.
#[cfg(any(test, test_support))]
pub fn refuse(part: &str) -> Refusal {
    REFUSED.with(|parts| parts.borrow_mut().push(part.to_string()));
    Refusal(part.to_string())
}

/// What a `refuse` holds until it is dropped.
#[cfg(any(test, test_support))]
pub struct Refusal(String);

#[cfg(any(test, test_support))]
impl Drop for Refusal {
    fn drop(&mut self) {
        REFUSED.with(|parts| {
            let mut parts = parts.borrow_mut();
            if let Some(at) = parts.iter().position(|part| *part == self.0) {
                parts.remove(at);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn the_undo_is_run_when_the_thread_panics_and_only_then() {
        let runs = Arc::new(AtomicU32::new(0));
        let ended = runs.clone();
        std::thread::spawn(move || {
            let _guard = on_panic(move || {
                ended.fetch_add(1, Ordering::SeqCst);
            });
        })
        .join()
        .unwrap();
        assert_eq!(runs.load(Ordering::SeqCst), 0, "a thread that ends in the usual way has nothing to undo");
        let died = runs.clone();
        let dead = std::thread::spawn(move || {
            let _guard = on_panic(move || {
                died.fetch_add(1, Ordering::SeqCst);
            });
            panic!("the work failed in the middle");
        })
        .join();
        assert!(dead.is_err());
        assert_eq!(runs.load(Ordering::SeqCst), 1, "a thread that dies of a panic undoes what it set");
    }
}
