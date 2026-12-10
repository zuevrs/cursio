//! What a program said, read without waiting for the pipe to end. A shell that is asked one question ends, but what its startup files started (a watcher, a tunnel, an update
//! check that runs in the background) was given the same pipe and holds it open after the shell has gone, and a read to the end of the pipe waits for the last of them: a
//! question that was answered in a tenth of a second, and a person's agents not found, for as long as that program runs. `Drain` reads in a thread of its own into a place that
//! the asker can look at: the asker waits for the program, and then a moment for the pipe to end, and takes what is there.

use std::io::{ErrorKind, Read};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// The time given to the pipe to end once the program has ended: what the program wrote is in the pipe before it ends, and a thread that reads takes it in a few
/// microseconds, so a pipe that is still open after this is held by something else.
pub(crate) const GRACE: Duration = Duration::from_millis(400);

/// A pipe that is read in the background. Its thread ends when the pipe does; one that is held for ever is a thread that waits for ever, and nothing else.
pub(crate) struct Drain {
    said: Arc<Mutex<Vec<u8>>>,
    ended: Receiver<()>,
}

impl Drain {
    /// Starts reading `pipe`. At most `most` bytes are kept: what is more is read and let go, so that a program that goes on talking is never left waiting to say it.
    pub(crate) fn start(mut pipe: impl Read + Send + 'static, most: usize) -> Drain {
        let said = Arc::new(Mutex::new(Vec::new()));
        let (done, ended) = mpsc::channel();
        let keep = Arc::clone(&said);
        std::thread::spawn(move || {
            let mut chunk = [0_u8; 8192];
            loop {
                match pipe.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(count) => {
                        let mut kept = keep.lock().unwrap_or_else(PoisonError::into_inner);
                        let room = most.saturating_sub(kept.len());
                        kept.extend_from_slice(&chunk[..count.min(room)]);
                    }
                    Err(error) if error.kind() == ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            // Nobody may be waiting any more: the asker has taken what there was.
            let _ = done.send(());
        });
        Drain { said, ended }
    }

    /// What was said, and whether the pipe had ended: all of it where it had, else what had come when `grace` ran out.
    pub(crate) fn finish(self, grace: Duration) -> (Vec<u8>, bool) {
        let ended = self.ended.recv_timeout(grace).is_ok();
        let said = std::mem::take(&mut *self.said.lock().unwrap_or_else(PoisonError::into_inner));
        (said, ended)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::time::Instant;

    /// A pipe that is fed by the test and ends when the feeder is let go: while the feeder is held it is a pipe that something else holds open.
    struct Fed(mpsc::Receiver<Vec<u8>>);

    impl Read for Fed {
        fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
            match self.0.recv() {
                Ok(bytes) => {
                    let count = bytes.len().min(into.len());
                    into[..count].copy_from_slice(&bytes[..count]);
                    Ok(count)
                }
                Err(_) => Ok(0),
            }
        }
    }

    #[test]
    fn a_pipe_that_ends_gives_all_that_was_said_and_says_that_it_ended() {
        let (feeder, pipe) = mpsc::channel();
        let drain = Drain::start(Fed(pipe), 1 << 20);
        feeder.send(b"one ".to_vec()).unwrap();
        feeder.send(b"two".to_vec()).unwrap();
        drop(feeder);
        let (said, ended) = drain.finish(Duration::from_secs(20));
        assert_eq!(said, b"one two");
        assert!(ended);
    }

    #[test]
    fn a_pipe_that_something_else_holds_open_is_not_waited_for_and_gives_what_came() {
        let (feeder, pipe) = mpsc::channel();
        feeder.send(b"an answer\n".to_vec()).unwrap();
        let drain = Drain::start(Fed(pipe), 1 << 20);
        let started = Instant::now();
        let (said, ended) = drain.finish(Duration::from_millis(300));
        assert_eq!(said, b"an answer\n", "what the program wrote is not lost with the pipe still open");
        assert!(!ended, "the pipe is held");
        assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(15)), "it waited for the grace and no longer");
        // The feeder is let go at the end, which ends the thread that waited.
        drop(feeder);
    }

    #[test]
    fn what_is_more_than_the_most_is_read_to_the_end_and_let_go() {
        let (feeder, pipe) = mpsc::channel();
        let drain = Drain::start(Fed(pipe), 10);
        for _ in 0..5 {
            feeder.send(vec![b'x'; 8]).unwrap();
        }
        drop(feeder);
        let (said, ended) = drain.finish(Duration::from_secs(20));
        assert_eq!(said, vec![b'x'; 10], "the first ten bytes are kept");
        assert!(ended, "and the rest was read, so the program was not left waiting");
    }
}
