//! What the window is told of a message that it gave to the line (`session_sends`): said once and truthfully, whichever way the line failed, and nothing at all when
//! the line works. The line here is a stand-in that takes so many frames and then fails, and the queue is the real one, so the failures that the window's own thread
//! cannot see (a write that fails after the message was accepted, a line that ends before the server answers) are made on purpose, the same way each time.

use super::sends::*;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

/// The question that follows a message on the line: in the window it is the request for the list of the server's panes.
const QUESTION: &[u8] = b"list of panes";

type Told = Arc<Mutex<Vec<Report>>>;

/// A ledger whose news is kept here, in the order that it came.
fn bound() -> (Arc<Wire>, Told) {
    let wire = Arc::new(Wire::new());
    let told: Told = Arc::default();
    let into = told.clone();
    wire.bind(move |report| into.lock().unwrap().push(report));
    (wire, told)
}

/// What was told since the last look: which try and what became of it.
fn news(told: &Told) -> Vec<(Attempt, Outcome)> {
    std::mem::take(&mut *told.lock().unwrap()).into_iter().map(|report| (report.attempt, report.outcome)).collect()
}

/// A line that takes `takes` frames and then refuses every one, as a socket does when its far end is gone. What it took is kept.
struct Line {
    took: Arc<Mutex<Vec<Vec<u8>>>>,
    takes: usize,
}

impl Write for Line {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.takes == 0 {
            return Err(std::io::ErrorKind::BrokenPipe.into());
        }
        self.takes -= 1;
        self.took.lock().unwrap().push(buf.to_vec());
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A connection whose writer thread is running over `line`: the way to it, what the thread was told to cut, and the thread.
struct Connection {
    writer: Writer,
    wire: Arc<Wire>,
    told: Told,
    took: Arc<Mutex<Vec<Vec<u8>>>>,
    cuts: Arc<AtomicUsize>,
    thread: std::thread::JoinHandle<()>,
}

fn connect(takes: usize) -> Connection {
    let (wire, told) = bound();
    let (queue, frames) = mpsc::channel();
    let took: Arc<Mutex<Vec<Vec<u8>>>> = Arc::default();
    let cuts = Arc::new(AtomicUsize::new(0));
    let thread = {
        let (wire, line, cuts) = (wire.clone(), Line { took: took.clone(), takes }, cuts.clone());
        std::thread::spawn(move || write_frames(frames, line, &wire, || { cuts.fetch_add(1, Ordering::SeqCst); }))
    };
    Connection { writer: Writer::new(queue, wire.clone(), QUESTION), wire, told, took, cuts, thread }
}

impl Connection {
    /// The writer has written everything that was queued, or has stopped: the queue is let go of and the thread is waited for.
    fn finish(self) -> (Arc<Wire>, Told, Vec<Vec<u8>>, usize) {
        drop(self.writer);
        self.thread.join().unwrap();
        let took = self.took.lock().unwrap().clone();
        (self.wire, self.told, took, self.cuts.load(Ordering::SeqCst))
    }
}

#[test]
fn a_message_the_line_took_is_heard_when_the_answer_to_the_question_after_it_comes() {
    let (wire, told) = bound();
    let one = Attempt::next();
    assert!(wire.begin(3, one));
    wire.written(one);
    assert!(news(&told).is_empty(), "written is not read");
    wire.asked();
    assert!(news(&told).is_empty(), "asked is not answered: the server may not have read it yet");
    wire.answered();
    assert_eq!(news(&told), vec![(one, Outcome::Heard)]);
    assert_eq!(wire.afloat(), 0, "what is heard is no longer followed");
    assert!(!wire.end(), "and the end of the line has nothing to say of it");
    assert!(news(&told).is_empty(), "a try is told once");
}

#[test]
fn an_answer_to_a_question_asked_before_the_message_is_not_its_proof() {
    let (wire, told) = bound();
    // Something else of the window asked the server for its panes first, and the message came after the question.
    wire.asked();
    let one = Attempt::next();
    assert!(wire.begin(3, one));
    wire.written(one);
    wire.asked();
    wire.answered();
    assert!(news(&told).is_empty(), "the first answer is to the first question, which the server may have answered before it read the message");
    wire.answered();
    assert_eq!(news(&told), vec![(one, Outcome::Heard)], "the second is to the question that came after it");
}

#[test]
fn the_answer_that_beats_the_writers_count_of_its_own_question_is_not_lost() {
    let (wire, told) = bound();
    let one = Attempt::next();
    assert!(wire.begin(3, one));
    wire.written(one);
    // The question is on the line, the server answers at once, and the reader is told before the writer has counted that the question was written.
    wire.answered();
    assert!(news(&told).is_empty());
    wire.asked();
    assert_eq!(news(&told), vec![(one, Outcome::Heard)], "counted at last, the question is already answered");
}

#[test]
fn a_line_that_ends_before_the_answer_leaves_the_message_unsure() {
    let (wire, told) = bound();
    let one = Attempt::next();
    assert!(wire.begin(3, one));
    wire.written(one);
    wire.asked();
    assert!(!wire.end(), "nothing waits for the writer");
    assert_eq!(news(&told), vec![(one, Outcome::Unsure)], "the server may have read it, and the window cannot say");
}

#[test]
fn a_line_that_ends_before_the_question_was_written_leaves_the_message_unsure() {
    let (wire, told) = bound();
    let one = Attempt::next();
    assert!(wire.begin(3, one));
    wire.written(one);
    wire.end();
    assert_eq!(news(&told), vec![(one, Outcome::Unsure)]);
}

#[test]
fn a_reader_that_is_done_cuts_the_line_only_where_the_writer_still_owes_a_message() {
    let cuts = Arc::new(AtomicUsize::new(0));
    let counting = |wire: &Wire| {
        let cuts = cuts.clone();
        wire.on_cut(move || {
            cuts.fetch_add(1, Ordering::SeqCst);
        });
    };
    let (idle, _) = bound();
    counting(&idle);
    assert!(!idle.end());
    assert_eq!(cuts.load(Ordering::SeqCst), 0, "a line that nothing waits on is left as it is");
    let (waiting, told) = bound();
    counting(&waiting);
    assert!(waiting.begin(3, Attempt::next()));
    assert!(waiting.end());
    assert_eq!(cuts.load(Ordering::SeqCst), 1, "a writer that is owed a message is let out of a line that nobody reads");
    assert!(news(&told).is_empty(), "and the writer says which way it went");
}

#[test]
fn a_message_that_the_line_took_after_the_reader_gave_it_up_is_unsure_too() {
    let (wire, told) = bound();
    let one = Attempt::next();
    assert!(wire.begin(3, one));
    assert!(wire.end(), "the writer still owes what it was given");
    assert!(news(&told).is_empty(), "what is queued is settled by the writer, which has not said yet");
    wire.written(one);
    assert_eq!(news(&told), vec![(one, Outcome::Unsure)]);
    assert_eq!(wire.afloat(), 0);
}

#[test]
fn a_write_that_fails_says_that_what_was_queued_did_not_leave() {
    let (wire, told) = bound();
    let (one, two) = (Attempt::next(), Attempt::next());
    assert!(wire.begin(3, one));
    assert!(wire.begin(3, two));
    wire.broke();
    assert_eq!(news(&told), vec![(one, Outcome::NotSent), (two, Outcome::NotSent)], "in the order that they were sent");
    assert_eq!(wire.afloat(), 0);
    assert!(!wire.begin(3, Attempt::next()), "and a line whose writer is gone takes no more");
}

#[test]
fn a_write_that_fails_leaves_what_was_written_before_it_to_the_end_of_the_line() {
    let (wire, told) = bound();
    let (one, two) = (Attempt::next(), Attempt::next());
    assert!(wire.begin(3, one));
    wire.written(one);
    wire.asked();
    assert!(wire.begin(3, two));
    wire.broke();
    assert_eq!(news(&told), vec![(two, Outcome::NotSent)], "only what was never written is certain not to have arrived");
    wire.end();
    assert_eq!(news(&told), vec![(one, Outcome::Unsure)], "what was written whole may have been read");
}

#[test]
fn a_line_that_is_down_refuses_the_message_before_it_is_queued_and_says_nothing_of_it() {
    let (wire, told) = bound();
    wire.end();
    assert!(!wire.begin(3, Attempt::next()));
    assert!(news(&told).is_empty(), "whoever sent it was told at once that it was not sent, and a second word would say it twice");
    assert_eq!(wire.afloat(), 0);
}

#[test]
fn a_queue_that_would_not_take_the_message_gives_it_back_without_a_word() {
    let (wire, told) = bound();
    let one = Attempt::next();
    assert!(wire.begin(3, one));
    wire.withdraw(one);
    assert_eq!(wire.afloat(), 0);
    wire.broke();
    assert!(news(&told).is_empty());
}

#[test]
fn two_messages_of_the_same_words_are_two_tries_and_each_is_told_on_its_own() {
    let (wire, told) = bound();
    let (first, second) = (Attempt::next(), Attempt::next());
    assert_ne!(first, second, "a try is never named by what was said");
    assert!(wire.begin(3, first));
    wire.written(first);
    wire.asked();
    assert!(wire.begin(3, second));
    wire.written(second);
    wire.answered();
    assert_eq!(news(&told), vec![(first, Outcome::Heard)], "the answer to the first question is the first message's only");
    wire.end();
    assert_eq!(news(&told), vec![(second, Outcome::Unsure)]);
}

#[test]
fn the_news_names_the_pane_that_the_message_was_typed_into() {
    let (wire, told) = bound();
    let (here, there) = (Attempt::next(), Attempt::next());
    assert!(wire.begin(3, here));
    assert!(wire.begin(9, there));
    wire.broke();
    let panes: Vec<(u32, Attempt)> = told.lock().unwrap().iter().map(|report| (report.pane, report.attempt)).collect();
    assert_eq!(panes, vec![(3, here), (9, there)]);
}

#[test]
fn the_ledger_follows_no_more_than_it_may_and_takes_the_next_when_one_is_settled() {
    let (wire, _told) = bound();
    let tries: Vec<Attempt> = (0..MOST_AFLOAT).map(|_| Attempt::next()).collect();
    for &each in &tries {
        assert!(wire.begin(3, each));
    }
    assert!(!wire.begin(3, Attempt::next()), "a line that took this many and answered none is not taking more");
    wire.withdraw(tries[0]);
    assert!(wire.begin(3, Attempt::next()), "room again");
    assert_eq!(wire.afloat(), MOST_AFLOAT);
}

#[test]
fn a_message_over_a_line_that_works_is_quiet_until_the_server_answers_and_goes_out_once() {
    let line = connect(usize::MAX);
    let one = Attempt::next();
    assert!(line.writer.send_marked(b"message".to_vec(), 3, one));
    let (wire, told, took, cuts) = line.finish();
    assert_eq!(took, vec![b"message".to_vec(), QUESTION.to_vec()], "the message once, and the question after it");
    assert_eq!(cuts, 0);
    assert!(news(&told).is_empty(), "written and asked: quiet while nothing is known");
    wire.answered();
    assert_eq!(news(&told), vec![(one, Outcome::Heard)]);
}

#[test]
fn a_write_that_fails_after_the_message_was_accepted_says_not_sent_and_cuts_the_line() {
    // The queue takes the message and says so; then the line refuses the first frame.
    let line = connect(0);
    let (one, two) = (Attempt::next(), Attempt::next());
    assert!(line.writer.send_marked(b"first".to_vec(), 3, one), "the queue took it: this is the answer that the window used to act on");
    let writer = line.writer.clone();
    let (wire, told, took, cuts) = line.finish();
    assert!(took.is_empty(), "nothing of it reached the line");
    assert_eq!(cuts, 1, "the line is cut once, so that the reader finds out");
    assert!(wire.is_over());
    assert_eq!(news(&told), vec![(one, Outcome::NotSent)], "and now the window is told what became of it");
    assert!(!writer.send_marked(b"second".to_vec(), 3, two), "a line that failed takes nothing more");
    assert!(news(&told).is_empty(), "and says nothing of what it did not take");
}

#[test]
fn every_message_queued_behind_the_one_that_failed_is_not_sent_and_the_ones_before_it_are_not_touched() {
    // The line takes the first message and its question, and refuses the third frame: the second message.
    let (wire, told) = bound();
    let (queue, frames) = mpsc::channel();
    let took: Arc<Mutex<Vec<Vec<u8>>>> = Arc::default();
    let writer = Writer::new(queue, wire.clone(), QUESTION);
    let (one, two, three) = (Attempt::next(), Attempt::next(), Attempt::next());
    assert!(writer.send_marked(b"one".to_vec(), 3, one));
    assert!(writer.send_marked(b"two".to_vec(), 3, two));
    assert!(writer.send_marked(b"three".to_vec(), 3, three));
    drop(writer);
    let cuts = AtomicUsize::new(0);
    write_frames(frames, Line { took: took.clone(), takes: 2 }, &wire, || {
        cuts.fetch_add(1, Ordering::SeqCst);
    });
    assert_eq!(*took.lock().unwrap(), vec![b"one".to_vec(), QUESTION.to_vec()]);
    assert_eq!(cuts.load(Ordering::SeqCst), 1);
    assert_eq!(news(&told), vec![(two, Outcome::NotSent), (three, Outcome::NotSent)], "what never left is certain not to have arrived");
    wire.end();
    assert_eq!(news(&told), vec![(one, Outcome::Unsure)], "the first was whole on the line and was not answered");
}

#[test]
fn a_line_that_fails_on_the_question_leaves_the_message_unsure_and_not_lost() {
    let (wire, told) = bound();
    let (queue, frames) = mpsc::channel();
    let took: Arc<Mutex<Vec<Vec<u8>>>> = Arc::default();
    let writer = Writer::new(queue, wire.clone(), QUESTION);
    let one = Attempt::next();
    assert!(writer.send_marked(b"one".to_vec(), 3, one));
    drop(writer);
    write_frames(frames, Line { took, takes: 1 }, &wire, || {});
    assert!(news(&told).is_empty(), "the message is whole on the line: it may have been read, so it is not said to be lost");
    wire.end();
    assert_eq!(news(&told), vec![(one, Outcome::Unsure)]);
}

#[test]
fn what_is_typed_is_no_business_of_the_ledger() {
    let line = connect(1);
    for key in [&b"a"[..], b"b", b"c"] {
        let _ = line.writer.send(key.to_vec());
    }
    let wire = line.wire.clone();
    let (_wire, told, took, _cuts) = line.finish();
    assert_eq!(took, vec![b"a".to_vec()], "the second key found the line refusing, as it always did");
    assert_eq!(wire.afloat(), 0);
    assert_eq!(wire.questions(), (0, 0), "no question is put after a key");
    assert!(news(&told).is_empty(), "and nobody is told that a key did not go");
}

#[test]
fn a_question_that_another_part_of_the_window_asked_is_counted_with_the_ones_that_follow_a_message() {
    let line = connect(usize::MAX);
    line.writer.send(QUESTION.to_vec()).unwrap();
    line.writer.send(b"not the question".to_vec()).unwrap();
    let wire = line.wire.clone();
    line.finish();
    assert_eq!(wire.questions(), (1, 0), "answers are counted the same way, so each question is");
}
