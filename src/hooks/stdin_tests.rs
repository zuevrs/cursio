//! Tests only: how a hook reads its report from a pipe where nothing can be asked whether a byte is there yet (the way of a Windows,
//! `report_when_it_comes`). The wait for the first byte is what a Unix does with `poll`; the rest is read to its end, up to a bound.

use super::*;
use std::time::{Duration, Instant};

/// A reader that gives each part after its own wait, as a pipe fed by a program does, and is then at its end.
struct Parts(std::collections::VecDeque<(Duration, Vec<u8>)>);

impl std::io::Read for Parts {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let Some((wait, mut part)) = self.0.pop_front() else { return Ok(0) };
        std::thread::sleep(wait);
        let count = into.len().min(part.len());
        into[..count].copy_from_slice(&part[..count]);
        if count < part.len() {
            part.drain(..count);
            self.0.push_front((Duration::ZERO, part));
        }
        Ok(count)
    }
}

fn parts(list: &[(u64, &str)]) -> Parts {
    Parts(list.iter().map(|(ms, text)| (Duration::from_millis(*ms), text.as_bytes().to_vec())).collect())
}

#[test]
fn a_report_that_is_there_is_read_whole() {
    let report = r#"{"hook_event_name":"Stop","session_id":"s1"}"#;
    assert_eq!(report_when_it_comes(parts(&[(0, report)]), Duration::from_millis(500)).as_deref(), Some(report));
}

#[test]
fn a_report_whose_rest_comes_after_its_first_byte_is_waited_for_to_its_end() {
    let got = report_when_it_comes(parts(&[(0, "{\"a\":"), (120, "1,\"b\":"), (120, "2}")]), Duration::from_millis(500));
    assert_eq!(got.as_deref(), Some("{\"a\":1,\"b\":2}"), "the wait is for the first byte only; after it the report is read to its end");
}

#[test]
fn nothing_in_time_is_no_report() {
    let begun = Instant::now();
    assert_eq!(report_when_it_comes(parts(&[(600, "{}")]), Duration::from_millis(30)), None, "a program that says nothing is not waited for");
    assert!(begun.elapsed() < crate::testkit::slack_below(Duration::from_millis(400), Duration::from_millis(600)), "and the hook is not held up by it");
}

#[test]
fn a_pipe_that_is_closed_with_nothing_in_it_is_no_report() {
    assert_eq!(report_when_it_comes(std::io::empty(), Duration::from_millis(500)), None);
}

#[test]
fn a_report_longer_than_a_mebibyte_is_cut_there_and_a_byte_that_is_no_text_is_the_replacement_letter() {
    let long = vec![b'{'; 2 << 20];
    let got = report_when_it_comes(std::io::Cursor::new(long), Duration::from_millis(500)).expect("a report");
    assert_eq!(got.len(), 1 << 20);
    let odd = report_when_it_comes(std::io::Cursor::new(vec![b'{', 0xff, b'}']), Duration::from_millis(500)).expect("a report");
    assert_eq!(odd, "{\u{fffd}}");
}
