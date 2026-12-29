//! A cell of the hostile-agent audit that no pass drove: a hook whose report comes and whose pipe is never closed. An agent writes the report of what it did to the standard input of the hook that
//! it runs, and closes it. One that keeps the end it writes to open (a program that the agent started holds a copy of it, or the agent never lets go) leaves the hook reading for an end that does not
//! come, and the agent that waits for its hooks waits for this one: the pane is told nothing of what the agent did.

use super::*;
use std::io::Read;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// A pipe that an agent has written to and has not closed: each part comes after its own wait, and then there is nothing in it for `open`, which no test outlasts. That is what an open pipe
/// that nobody writes to is.
struct OpenPipe {
    parts: std::collections::VecDeque<(Duration, Vec<u8>)>,
    open: Duration,
}

impl Read for OpenPipe {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let Some((wait, mut part)) = self.parts.pop_front() else {
            std::thread::sleep(self.open);
            return Ok(0);
        };
        std::thread::sleep(wait);
        let count = into.len().min(part.len());
        into[..count].copy_from_slice(&part[..count]);
        if count < part.len() {
            part.drain(..count);
            self.parts.push_front((Duration::ZERO, part));
        }
        Ok(count)
    }
}

fn open_pipe(list: &[(u64, &str)]) -> OpenPipe {
    OpenPipe { parts: list.iter().map(|(ms, text)| (Duration::from_millis(*ms), text.as_bytes().to_vec())).collect(), open: Duration::from_secs(600) }
}

/// What `read` gives of the pipe and after how long, on a thread of its own: a read that does not end is the find, and it is to be a failure of the test and not a test that does not end.
fn read_on_a_thread(read: impl FnOnce(OpenPipe) -> String + Send + 'static, pipe: OpenPipe) -> Receiver<(String, Duration)> {
    let (done, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let began = Instant::now();
        let text = read(pipe);
        let _ = done.send((text, began.elapsed()));
    });
    answer
}

const REPORT: &str = r#"{"hook_event_name":"Stop","session_id":"s","cwd":"/w/app"}"#;

#[test]
fn a_report_whose_pipe_is_never_closed_is_read_as_far_as_it_came_and_a_pipe_with_nothing_in_it_is_not_waited_for_without_end() {
    let (first, second) = REPORT.split_at(20);
    let cases = vec![
        ("the report came whole", read_on_a_thread(read_report, open_pipe(&[(0, REPORT)])), REPORT),
        ("the report came in two parts, a tenth of a second apart", read_on_a_thread(read_report, open_pipe(&[(0, first), (100, second)])), REPORT),
        ("nothing came", read_on_a_thread(read_report, open_pipe(&[])), ""),
        (
            "the way of a Windows, which waits for the first byte and then for the rest",
            read_on_a_thread(|pipe| report_when_it_comes(pipe, Duration::from_millis(20)).unwrap_or_default(), open_pipe(&[(0, REPORT)])),
            REPORT,
        ),
    ];
    for (what, answer, wanted) in cases {
        let (text, took) = answer
            .recv_timeout(crate::testkit::slack_for(Duration::from_secs(30)))
            .unwrap_or_else(|_| panic!("{what}: the hook is still reading, for the end of a pipe that is open and that nobody writes to"));
        assert_eq!(text, wanted, "{what}");
        assert!(took < crate::testkit::slack_for(Duration::from_secs(20)), "{what}: it took {took:?}");
    }
}
