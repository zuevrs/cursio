//! What the holder of a warm adapter makes of a read of what the Thread says (`warm::read_said`, b2797). The end of the Thread is a read that gives nothing, and a read that
//! was asleep when the end was shut is now and then not woken by macOS 15: the holder reads with a deadline and, when it runs out, asks again, which finds the end that was
//! shut. A read that runs out of its time is therefore never the end, and a read that fails is. No program is started: a stream that gives what it is told to, and one pair of
//! sockets.

use crate::acp::warm::read_said;
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

/// A stream that gives what it is told to, one read at a time, and says end of file when it has no more.
struct Script(VecDeque<io::Result<Vec<u8>>>);

impl Read for Script {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.0.pop_front() {
            Some(Ok(bytes)) => {
                buf[..bytes.len()].copy_from_slice(&bytes);
                Ok(bytes.len())
            }
            Some(Err(error)) => Err(error),
            None => Ok(0),
        }
    }
}

fn script(steps: Vec<io::Result<Vec<u8>>>) -> Script {
    Script(steps.into())
}

#[test]
fn a_read_that_ran_out_of_time_or_was_cut_is_asked_again_and_is_no_end_of_the_thread() {
    let mut said = script(vec![
        Err(io::ErrorKind::WouldBlock.into()),
        Err(io::ErrorKind::TimedOut.into()),
        Err(io::ErrorKind::Interrupted.into()),
        Ok(b"hello\n".to_vec()),
        Err(io::ErrorKind::WouldBlock.into()),
    ]);
    let mut buf = [0u8; 64];
    assert_eq!(read_said(&mut said, &mut buf), Some(6), "what the Thread said comes through the reads that found nothing");
    assert_eq!(&buf[..6], b"hello\n");
    assert_eq!(read_said(&mut said, &mut buf), None, "a read that found nothing is asked again, and the end of the Thread is found");
}

#[test]
fn a_read_that_failed_is_the_end_of_the_thread_and_so_is_one_that_gives_nothing() {
    for kind in [io::ErrorKind::ConnectionReset, io::ErrorKind::BrokenPipe, io::ErrorKind::UnexpectedEof, io::ErrorKind::PermissionDenied] {
        let mut said = script(vec![Err(kind.into()), Ok(b"later".to_vec())]);
        assert_eq!(read_said(&mut said, &mut [0u8; 8]), None, "{kind:?}");
    }
    assert_eq!(read_said(&mut script(Vec::new()), &mut [0u8; 8]), None, "end of file");
}

#[test]
fn a_socket_that_is_read_with_a_deadline_gives_what_comes_after_it_and_then_the_end() {
    let (mut thread, mut holder) = UnixStream::pair().expect("a pair of sockets");
    holder.set_read_timeout(Some(Duration::from_millis(20))).expect("a deadline");
    let saying = std::thread::spawn(move || {
        // Late enough for several deadlines to run out, with the slack of a loaded machine, and then the Thread ends as the holder's door is told: its way in is shut.
        std::thread::sleep(crate::testkit::slack_for(Duration::from_millis(150)));
        thread.write_all(b"first\n").expect("said");
        std::thread::sleep(crate::testkit::slack_for(Duration::from_millis(100)));
        thread.shutdown(std::net::Shutdown::Write).expect("the end is shut");
        thread
    });
    let mut buf = [0u8; 64];
    assert_eq!(read_said(&mut holder, &mut buf), Some(6), "the first words came after the first deadline ran out");
    assert_eq!(&buf[..6], b"first\n");
    assert_eq!(read_said(&mut holder, &mut buf), None, "and the end of the Thread after that");
    let _thread = saying.join().expect("the Thread's side ended");
}
