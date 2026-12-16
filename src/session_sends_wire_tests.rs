//! What the window is told of a message that it gave to the line (`Session::input_marked`), over the real session: a line that is not up refuses before anything is queued and says
//! nothing; a line that took the message and failed to write it says that it did not leave and is cut; a line that wrote it and ended before the server answered says that it is
//! unsure; a server that answers is heard, once, and nothing is said again when the window is back on a new connection; a line that follows as many messages as it may refuses the next.
//! The far ends are stand-ins that a test writes (nothing here starts an agent or a program in a pane).

use super::hostile_kit::{Closing, Scripted, info, pane_of, scripted, welcome_bytes};
use super::*;
use crate::testkit::slack_for;
use futures::channel::mpsc::UnboundedReceiver;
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
        // A closed session keeps no pane (`Session::register`) and would tell it nothing, whatever became of a message: a test that waits for the news would run out of time, and one that
        // says that nothing was told would pass for no reason.
        assert!(lock(&session.shared.sinks).contains_key(&pane), "the session took the pane, so that what it is told is heard (is the session closed?)");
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
    /// Answers the first question and hangs up on the second, having read the message that came before it: the first message was answered, and the line goes with the second.
    GoesAtTheSecondQuestion,
}

fn far_end(heard: Arc<Heard>, first: Far) -> Scripted {
    scripted(move |number, mut write, mut read| {
        let _ = write.write_all(&welcome_bytes(5, vec![info(1)]));
        let how = if number == 0 { first } else { Far::Answers };
        let mut questions = 0;
        while let Ok(raw) = wire::read_raw(&mut read) {
            match raw.into_incoming() {
                Ok(wire::Incoming::Input { pane, data }) => lock(&heard.typed).push((number, pane, data)),
                Ok(wire::Incoming::Request(Request::List)) => {
                    heard.lists.fetch_add(1, Ordering::SeqCst);
                    questions += 1;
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
                        Far::GoesAtTheSecondQuestion => {
                            if questions == 1 {
                                let _ = write.write_all(&wire::control(&Reply::Panes(vec![info(1)])));
                            } else {
                                let _ = write.shutdown(std::net::Shutdown::Both);
                                return;
                            }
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

/// A line that holds the first frame that it is given until the test lets go of its gate (or drops it), and then refuses it, as a socket does that the other end has closed: what is sent
/// in the meantime is queued behind that frame, so a test knows that it was queued before the line failed.
struct HeldThenBroken(mpsc::Receiver<()>);

impl std::io::Write for HeldThenBroken {
    fn write(&mut self, _bytes: &[u8]) -> std::io::Result<usize> {
        let _ = self.0.recv();
        Err(std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A line that takes everything it is given and keeps it, for a test that looks at what was written to it.
#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Kept {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        lock(&self.0).extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A stand-in session that the window has not let go of, running the panes `panes`. `Session::from_panes_for_test` makes a CLOSED one, and a closed session keeps no pane that is registered
/// with it (`Session::register`), so nothing that became of a message would ever reach the pane that a test watches.
fn open_stand_in(panes: &[u32]) -> Session {
    let session = Session::from_panes_for_test(1, panes.iter().map(|id| info(*id)).collect());
    session.shared.closed.store(false, Ordering::Release);
    session
}

/// The ledger of the connection that a session's line is.
fn wire_of(session: &Session) -> Arc<Wire> {
    match &*lock(&session.shared.link) {
        Link::Up(writer) => writer.wire().clone(),
        _ => panic!("the line is up"),
    }
}

/// A session whose line is up and whose writer thread writes to `line`: what a test wants where it must break the write after the message was accepted. The count is how many times the line
/// was cut.
fn on_a_line(line: impl std::io::Write + Send + 'static, panes: &[u32]) -> (Session, Arc<AtomicUsize>) {
    let session = open_stand_in(panes);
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
    assert_eq!(pane.reports, vec![(first, Outcome::NotSent)], "the pane that the message was typed into is told of it once, and of nothing else");
}

#[test]
fn a_line_that_is_not_up_refuses_before_anything_is_queued_and_says_nothing() {
    let session = open_stand_in(&[1]);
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
    let session = open_stand_in(&[1]);
    let mut pane = Watched::new(&session, 1);
    let (queue, frames) = mpsc::channel::<Out>();
    drop(frames);
    let wire = Arc::new(Wire::new());
    bind_wire(&session.shared, &wire);
    *lock(&session.shared.link) = Link::Up(Writer::new(queue, wire.clone(), list_frame()));
    assert!(!session.input_marked(1, b"words\r", Attempt::next()), "the words stay with their sender");
    assert_eq!(wire.afloat(), 0, "and the ledger does not follow what was given back");
    std::thread::sleep(Duration::from_millis(100));
    pane.take();
    assert!(pane.reports.is_empty(), "{:?}", pane.reports);
}

#[test]
fn two_messages_of_the_same_words_are_two_tries_and_each_is_told_for_itself() {
    // The line holds the first frame until the test lets go, so that the second message is queued behind the first before the line fails, and both are told what became of them.
    let (release, held) = mpsc::channel::<()>();
    let (session, cuts) = on_a_line(HeldThenBroken(held), &[1]);
    let mut pane = Watched::new(&session, 1);
    let (first, second) = (Attempt::next(), Attempt::next());
    assert_ne!(first, second, "a try is never named by what was said");
    assert!(session.input_marked(1, b"same words\r", first));
    assert!(session.input_marked(1, b"same words\r", second), "queued behind the first, which the line still holds");
    drop(release);
    assert!(pane.wait("both to be told", |pane| pane.reports.len() >= 2), "each of the two tries is told what became of it");
    assert_eq!(
        pane.reports,
        vec![(first, Outcome::NotSent), (second, Outcome::NotSent)],
        "each is told once and for itself, in the order that they were sent, though the words are the same"
    );
    assert!(pane.wait("the line to be cut", |_| cuts.load(Ordering::SeqCst) >= 1));
    assert_eq!(cuts.load(Ordering::SeqCst), 1, "one failed write cut the line once, for both");
}

#[test]
fn a_message_that_was_answered_stays_answered_when_the_line_goes_on_the_next_and_neither_is_said_again() {
    let heard = Arc::new(Heard::default());
    let far = far_end(heard.clone(), Far::GoesAtTheSecondQuestion);
    let session = near(&far);
    let mut pane = Watched::new(&session, 1);
    // Three messages of the same words, the first two on one line: the server answers the first, and the line goes at the second.
    let (answered, cut_off) = (Attempt::next(), Attempt::next());
    assert!(session.input_marked(1, b"same words\r", answered));
    assert!(pane.wait("the answer", |pane| pane.told_of(answered) == vec![Outcome::Heard]), "the server read the first, and said so");
    assert!(session.input_marked(1, b"same words\r", cut_off));
    assert!(pane.wait("the line to end", |pane| pane.told_of(cut_off) == vec![Outcome::Unsure]), "the second left, and nobody answered for it");
    assert!(pane.wait("the window to be back", |pane| pane.news.contains(&"reconnected")), "the window found its server again");
    // The new connection has a ledger of its own: a message on it is heard, and neither of the two before it is told again or said again.
    let next = Attempt::next();
    assert!(session.input_marked(1, b"same words\r", next));
    assert!(pane.wait("the answer on the new line", |pane| pane.told_of(next) == vec![Outcome::Heard]));
    let typed = heard.typed();
    assert_eq!(typed.iter().filter(|(number, _, data)| *number == 0 && data == b"same words\r").count(), 2, "each of the first two was said once, to the first server: {typed:?}");
    assert_eq!(typed.iter().filter(|(number, _, data)| *number == 1 && data == b"same words\r").count(), 1, "and only the new one to the next: {typed:?}");
    assert_eq!(pane.told_of(answered), vec![Outcome::Heard], "the answered one was not told again when the line ended after it");
    assert_eq!(pane.told_of(cut_off), vec![Outcome::Unsure], "and the one that was cut off is told once, and is no business of the answered one");
    assert_eq!(pane.reports.len(), 3, "one word for each of the three tries: {:?}", pane.reports);
}

#[test]
fn a_line_that_follows_as_many_messages_as_it_may_refuses_the_next_before_anything_is_queued_and_says_nothing() {
    // The line takes every frame and no server answers, so each message stays afloat, waiting for its answer.
    let written = Kept::default();
    let (session, _cuts) = on_a_line(written.clone(), &[1]);
    let mut pane = Watched::new(&session, 1);
    let tries: Vec<Attempt> = (0..sends::MOST_AFLOAT).map(|_| Attempt::next()).collect();
    for &attempt in &tries {
        assert!(session.input_marked(1, b"words\r", attempt), "{attempt:?} is taken: the line is not full yet");
    }
    assert!(!session.input_marked(1, b"one more\r", Attempt::next()), "the sender keeps its words");
    // What the writer was given is each message and the question after it, and nothing of the one that was refused.
    let whole = sends::MOST_AFLOAT * (wire::input(1, b"words\r").len() + list_frame().len());
    assert!(pane.wait("the writer to write what it was given", |_| lock(&written.0).len() >= whole), "everything that was taken is written");
    let bytes = lock(&written.0).clone();
    assert_eq!(bytes.len(), whole, "and not a frame more");
    assert!(!bytes.windows(b"one more".len()).any(|piece| piece == b"one more"), "the refused message was never queued");
    pane.take();
    assert!(pane.reports.is_empty(), "nothing is told of what is afloat or of what was refused: {:?}", pane.reports);
    // An answer is room for one more: the refusal was no state that lasts.
    wire_of(&session).answered();
    assert!(pane.wait("the first answer", |pane| pane.told_of(tries[0]) == vec![Outcome::Heard]), "the answer is the first message's");
    assert!(session.input_marked(1, b"now there is room\r", Attempt::next()), "the line takes the next one again");
}
