//! What the window is told of a message that it gave to the line (`Session::input_marked`), over the real session: a line that is not up refuses before anything is queued and says
//! nothing; a line that took the message and failed to write it says that it did not leave and is cut; a line that wrote it and ended before the server answered says that it is
//! unsure; a server that answers is heard, once, and nothing is said again when the window is back on a new connection. The far ends are stand-ins that a test writes (nothing here
//! starts an agent or a program in a pane).

use super::hostile_kit::{Closing, Scripted, info, pane_of, scripted, welcome_bytes};
use super::*;
use crate::testkit::slack_for;
use futures::channel::mpsc::UnboundedReceiver;
use std::io::Write as _;
use std::sync::atomic::AtomicUsize;

/// What a pane of the window has been told so far: what became of its messages, and the news of its connection, in their order.
struct Watched {
    rx: UnboundedReceiver<Incoming>,
    _sink: Arc<Sink>,
    reports: Vec<(Attempt, Outcome)>,
    news: Vec<&'static str>,
}

impl Watched {
    fn new(session: &Session, pane: u32) -> Watched {
        let (sink, rx) = pane_of(session, pane);
        Watched { rx, _sink: sink, reports: Vec::new(), news: Vec::new() }
    }

    fn take(&mut self) {
        while let Ok(item) = self.rx.try_recv() {
            match item {
                Incoming::Attempt(attempt, outcome) => self.reports.push((attempt, outcome)),
                Incoming::Reconnecting => self.news.push("reconnecting"),
                Incoming::Reconnected => self.news.push("reconnected"),
                Incoming::Lost => self.news.push("lost"),
                _ => {}
            }
        }
    }

    /// Waits until `done` says so of what the pane has been told, for as long as a slow machine needs. Whether it did.
    fn wait(&mut self, what: &str, mut done: impl FnMut(&Watched) -> bool) -> bool {
        let until = Instant::now() + slack_for(Duration::from_secs(15));
        loop {
            self.take();
            if done(self) {
                return true;
            }
            if Instant::now() >= until {
                eprintln!("waited for {what}: {:?} {:?}", self.reports, self.news);
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn told_of(&self, attempt: Attempt) -> Vec<Outcome> {
        self.reports.iter().filter(|(told, _)| *told == attempt).map(|(_, outcome)| *outcome).collect()
    }
}

/// What a far end heard of the window, over every connection it made: what was typed (the number of the connection, the pane and the bytes), and how many times it was asked for its list.
#[derive(Default)]
struct Heard {
    typed: Mutex<Vec<(usize, u32, Vec<u8>)>>,
    lists: AtomicUsize,
}

impl Heard {
    fn typed(&self) -> Vec<(usize, u32, Vec<u8>)> {
        lock(&self.typed).clone()
    }
}

/// What the first connection of a far end does once it has read a message and the question that follows it; the connections after it answer.
#[derive(Clone, Copy, PartialEq)]
enum Far {
    /// Answers every question, as a server does.
    Answers,
    /// Hangs up on the question, having read everything before it: the message was read, and what the server made of it is not to be known.
    GoesAtTheQuestion,
    /// Says something else (output of the pane) and hangs up: it spoke after the message, and answered nothing.
    SpeaksAndGoes,
}

fn far_end(heard: Arc<Heard>, first: Far) -> Scripted {
    scripted(move |number, mut write, mut read| {
        let _ = write.write_all(&welcome_bytes(5, vec![info(1)]));
        let how = if number == 0 { first } else { Far::Answers };
        while let Ok(raw) = wire::read_raw(&mut read) {
            match raw.into_incoming() {
                Ok(wire::Incoming::Input { pane, data }) => lock(&heard.typed).push((number, pane, data)),
                Ok(wire::Incoming::Request(Request::List)) => {
                    heard.lists.fetch_add(1, Ordering::SeqCst);
                    match how {
                        Far::Answers => {
                            let _ = write.write_all(&wire::control(&Reply::Panes(vec![info(1)])));
                        }
                        Far::GoesAtTheQuestion => {
                            let _ = write.shutdown(std::net::Shutdown::Both);
                            return;
                        }
                        Far::SpeaksAndGoes => {
                            let _ = write.write_all(&wire::output(1, b"the pane says something"));
                            let _ = write.shutdown(std::net::Shutdown::Both);
                            return;
                        }
                    }
                }
                _ => {}
            }
        }
    })
}

/// A session of this Mac's kind on a far end: it looks for its server again when the line goes.
fn near(far_end: &Scripted) -> Closing {
    let reach = Reach {
        existing: far_end.connect.clone(),
        start: far_end.connect.clone(),
        give_up: slack_for(Duration::from_secs(10)),
        greeting: slack_for(Duration::from_secs(10)),
        pace: Pace::Near,
        host: String::new(),
    };
    Closing(Session::over((far_end.connect)().unwrap(), true, Some(reach)).unwrap())
}

/// A line that takes nothing: every write to it fails, as a socket does that the other end has closed.
struct Broken;

impl std::io::Write for Broken {
    fn write(&mut self, _bytes: &[u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A session whose line is up and whose writer thread writes to `line`: what a test wants where it must break the write after the message was accepted. The count is how many times the line
/// was cut.
fn on_a_line(line: impl std::io::Write + Send + 'static, panes: &[u32]) -> (Session, Arc<AtomicUsize>) {
    let session = Session::from_panes_for_test(1, panes.iter().map(|id| info(*id)).collect());
    let (queue, frames) = mpsc::channel::<Out>();
    let wire = Arc::new(Wire::new());
    let cuts = Arc::new(AtomicUsize::new(0));
    let (follows, counted) = (wire.clone(), cuts.clone());
    std::thread::spawn(move || {
        write_frames(frames, line, &follows, || {
            counted.fetch_add(1, Ordering::SeqCst);
        })
    });
    bind_wire(&session.shared, &wire);
    *lock(&session.shared.link) = Link::Up(Writer::new(queue, wire, list_frame()));
    (session, cuts)
}

#[test]
fn a_message_that_the_server_read_is_heard_once_and_what_is_typed_is_not_followed() {
    let heard = Arc::new(Heard::default());
    let far = far_end(heard.clone(), Far::Answers);
    let session = near(&far);
    let mut pane = Watched::new(&session, 1);
    let attempt = Attempt::next();
    assert!(session.input_marked(1, b"hello\r", attempt), "the line took it");
    assert!(pane.wait("the answer", |pane| pane.told_of(attempt) == vec![Outcome::Heard]), "the server read it, and the window is told so");
    assert_eq!(heard.typed(), vec![(0, 1, b"hello\r".to_vec())], "it was said to the server once");
    assert_eq!(heard.lists.load(Ordering::SeqCst), 1, "behind it was one question, and no more");
    // What is typed is no message: nothing follows it, and nothing is asked for it.
    assert!(session.input(1, b"typing"));
    let second = Attempt::next();
    assert!(session.input_marked(1, b"again\r", second));
    assert!(pane.wait("the second answer", |pane| pane.told_of(second) == vec![Outcome::Heard]));
    assert_eq!(heard.typed().len(), 3);
    assert_eq!(heard.lists.load(Ordering::SeqCst), 2, "one question for each message, none for typing");
    assert_eq!(pane.reports.len(), 2, "and nothing was said of the typing or said twice");
}

#[test]
fn a_line_that_ends_before_the_server_answered_says_unsure_and_nothing_is_said_again_when_the_window_is_back() {
    let heard = Arc::new(Heard::default());
    let far = far_end(heard.clone(), Far::GoesAtTheQuestion);
    let session = near(&far);
    let mut pane = Watched::new(&session, 1);
    let attempt = Attempt::next();
    assert!(session.input_marked(1, b"is it there\r", attempt));
    assert!(pane.wait("the line to end", |pane| pane.told_of(attempt) == vec![Outcome::Unsure]), "the message left, and nobody answered for it");
    assert!(pane.wait("the window to be back", |pane| pane.news.contains(&"reconnected")), "the window found its server again");
    // A message on the new connection is heard; the server has read, in order, everything that came before it.
    let next = Attempt::next();
    assert!(session.input_marked(1, b"second\r", next));
    assert!(pane.wait("the answer on the new line", |pane| pane.told_of(next) == vec![Outcome::Heard]));
    let typed = heard.typed();
    assert_eq!(typed.iter().filter(|(_, _, data)| data == b"is it there\r").count(), 1, "the first message was not said again: {typed:?}");
    assert_eq!(typed.iter().filter(|(_, _, data)| data == b"second\r").count(), 1, "{typed:?}");
    assert_eq!(pane.told_of(attempt), vec![Outcome::Unsure], "and it is not told again");
}

#[test]
fn a_server_that_spoke_after_the_message_and_never_answered_the_question_has_not_proved_that_it_read_it() {
    let heard = Arc::new(Heard::default());
    let far = far_end(heard.clone(), Far::SpeaksAndGoes);
    let session = near(&far);
    let mut pane = Watched::new(&session, 1);
    let attempt = Attempt::next();
    assert!(session.input_marked(1, b"something\r", attempt));
    assert!(pane.wait("the line to end", |pane| !pane.told_of(attempt).is_empty()));
    assert_eq!(pane.told_of(attempt), vec![Outcome::Unsure], "what the server said is no answer to it");
}

#[test]
fn a_write_that_fails_after_the_message_was_taken_says_not_sent_cuts_the_line_and_refuses_what_comes_after() {
    let (session, cuts) = on_a_line(Broken, &[1, 2]);
    let mut pane = Watched::new(&session, 1);
    let mut other = Watched::new(&session, 2);
    let (first, second) = (Attempt::next(), Attempt::next());
    assert!(session.input_marked(1, b"lost\r", first), "the queue took it: that is all that the window knew");
    assert!(pane.wait("the write to fail", |pane| pane.told_of(first) == vec![Outcome::NotSent]), "and then it is told that it never left");
    // The writer says what became of the message, then cuts the line, then ends: a test that looks at once may look between the three.
    assert!(pane.wait("the line to be cut", |_| cuts.load(Ordering::SeqCst) >= 1), "the line is cut, so that the reader finds out at once");
    assert!(!session.input_marked(1, b"too late\r", second), "nothing more is taken on a line that failed");
    assert!(pane.wait("the writer to be gone", |_| !session.input(1, b"typing")), "nor is typing, once the thread that wrote is gone");
    assert_eq!(cuts.load(Ordering::SeqCst), 1, "the line was cut once");
    other.take();
    assert!(other.reports.is_empty(), "and what became of a message is told to its own pane only");
    pane.take();
    assert!(pane.told_of(second).is_empty());
}

#[test]
fn a_line_that_is_not_up_refuses_before_anything_is_queued_and_says_nothing() {
    let session = Session::from_panes_for_test(1, vec![info(1)]);
    let mut pane = Watched::new(&session, 1);
    for link in [Link::Down, Link::Mending(Vec::new())] {
        *lock(&session.shared.link) = link;
        let attempt = Attempt::next();
        assert!(!session.input_marked(1, b"words\r", attempt), "the sender keeps its words");
    }
    std::thread::sleep(Duration::from_millis(100));
    pane.take();
    assert!(pane.reports.is_empty(), "a message that was refused was never followed: {:?}", pane.reports);
}

#[test]
fn a_queue_that_cannot_take_the_message_gives_it_back_and_says_nothing() {
    let session = Session::from_panes_for_test(1, vec![info(1)]);
    let mut pane = Watched::new(&session, 1);
    let (queue, frames) = mpsc::channel::<Out>();
    drop(frames);
    let wire = Arc::new(Wire::new());
    bind_wire(&session.shared, &wire);
    *lock(&session.shared.link) = Link::Up(Writer::new(queue, wire, list_frame()));
    assert!(!session.input_marked(1, b"words\r", Attempt::next()), "the words stay with their sender");
    std::thread::sleep(Duration::from_millis(100));
    pane.take();
    assert!(pane.reports.is_empty(), "{:?}", pane.reports);
}

#[test]
fn two_messages_of_the_same_words_are_two_tries_and_each_is_told_for_itself() {
    let (session, _cuts) = on_a_line(Broken, &[1]);
    let mut pane = Watched::new(&session, 1);
    let (first, second) = (Attempt::next(), Attempt::next());
    assert!(session.input_marked(1, b"same words\r", first));
    // The first one is the one that the line failed on; the second was queued behind it, or is refused: either way it is told for itself, and never as the first.
    let took = session.input_marked(1, b"same words\r", second);
    assert!(pane.wait("the first", |pane| pane.told_of(first) == vec![Outcome::NotSent]));
    if took {
        assert!(pane.wait("the second", |pane| pane.told_of(second) == vec![Outcome::NotSent]));
    }
    assert_eq!(pane.reports.iter().filter(|(told, _)| *told == first).count(), 1, "{:?}", pane.reports);
}
