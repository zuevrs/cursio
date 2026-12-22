//! Words that are held to a count are typed once for it (`server_typed_once`): sent again after a word back that was lost, to an agent that has said nothing since, they are told `Ok` and are not typed a
//! second time; words that were not typed are typed when they are sent again; and what is not words held to a count is as it was.
//!
//! The server is a test server with one pane whose agent waits (no program, no terminal). The requests are given to `Server::handle` as a window's connection gives them, with no Return after the words so
//! that the word back is said at once, and what is typed into the pane is read from the channel that the test pane keeps for it.

use super::typed_once::{TYPED_ONCE_FOR, TypedOnce, digest_of};
use super::*;

/// An unusual number: a pane's number is the key of stores that every test of the binary shares.
const PANE: u32 = 4420;

type Frame = Arc<Vec<u8>>;

struct Seat {
    server: Arc<Server>,
    window: Arc<Client>,
    heard: mpsc::Receiver<Frame>,
    typed: mpsc::Receiver<Vec<u8>>,
    /// The far end of the window's socket, kept open.
    _far_end: UnixStream,
}

/// A server with the pane of an agent that waits for its person, and a window's connection to it that is told only what it is answered.
fn seat() -> Seat {
    let server = Server::new_test_server();
    let typed = server.add_test_pane(PANE, None, "claude", None);
    let (out, heard) = mpsc::sync_channel::<Frame>(1024);
    let (stream, far_end) = UnixStream::pair().expect("a pair of sockets");
    let window = Arc::new(Client { id: 1, out, stream, alive: Arc::new(AtomicBool::new(true)), outside: true, native: false, feeds: AtomicBool::new(false), tabs: false, lag: Arc::new(Lag::default()) });
    server.say_test_pane(PANE, AgentState::Waiting, Some("claude"), Some("Claude needs your permission to use Bash"));
    Seat { server, window, heard, typed, _far_end: far_end }
}

impl Seat {
    /// How many times the agent has said anything: the count that words are written for.
    fn said(&self) -> u64 {
        lock(&self.server.pane(PANE).expect("the pane").inner).status.as_ref().map_or(0, |status| status.serial)
    }

    /// The agent goes on and asks again, in the very same words.
    fn asks_again(&self) {
        self.server.say_test_pane(PANE, AgentState::Working, Some("claude"), None);
        self.server.say_test_pane(PANE, AgentState::Waiting, Some("claude"), Some("Claude needs your permission to use Bash"));
    }

    /// Words held to the count `said`, as a window on another computer has them typed (the person's own, forced past the refusal that comes where the agent waits for them).
    fn say_if(&self, text: &str, said: u64) -> Vec<Reply> {
        let request = Request::SayIf { pane: PANE, text: text.to_string(), enter: false, said, from: None, force: true };
        assert!(self.server.handle(&self.window, request), "the connection goes on");
        self.told()
    }

    /// Words that are held to no count, with the same force.
    fn say(&self, text: &str) -> Vec<Reply> {
        let request = Request::Say { pane: PANE, text: text.to_string(), enter: false, from: None, when_idle: false, force: true };
        assert!(self.server.handle(&self.window, request), "the connection goes on");
        self.told()
    }

    /// What the window was answered since it last looked.
    fn told(&self) -> Vec<Reply> {
        let mut replies = Vec::new();
        for frame in self.heard.try_iter() {
            let mut bytes = &frame[..];
            if let Some(wire::Outgoing::Reply(reply)) = wire::read_raw(&mut bytes).ok().and_then(|raw| raw.into_outgoing().ok()) {
                replies.push(reply);
            }
        }
        replies
    }

    /// What was typed into the pane since it was asked last.
    fn typed(&self) -> Vec<Vec<u8>> {
        self.typed.try_iter().collect()
    }
}

#[test]
fn the_same_words_for_the_same_count_are_typed_once_and_other_words_or_another_count_are_typed() {
    let mut typed = TypedOnce::default();
    let start = Instant::now();
    let (ada, bob) = (digest_of("Ada", true), digest_of("Bob", true));
    assert!(typed.claim(7, 41, ada, start), "the first time they are typed");
    assert!(!typed.claim(7, 41, ada, start), "and the very same words for the very same count are not, however soon");
    assert!(!typed.claim(7, 41, ada, start + TYPED_ONCE_FOR - Duration::from_secs(1)), "nor until the time is over");
    // Other words for the question, the same words for another count, and the same words in another pane are what they are, typed.
    assert!(typed.claim(7, 41, bob, start), "other words are another reply to the question, and are heard");
    assert!(typed.claim(7, 42, bob, start), "the same words for another count are for another question");
    assert!(typed.claim(8, 42, bob, start), "the same words and count in another pane are another agent's");
    assert!(!typed.claim(8, 42, bob, start), "and that pane has them typed");
    // The time is over, and an agent that has not gone on has not taken them.
    assert!(typed.claim(8, 42, bob, start + TYPED_ONCE_FOR + Duration::from_secs(1)));
}

#[test]
fn words_that_were_not_typed_are_given_back_and_only_those() {
    let mut typed = TypedOnce::default();
    let now = Instant::now();
    let (ada, bob) = (digest_of("Ada", true), digest_of("Bob", true));
    assert!(typed.claim(7, 41, ada, now));
    // What was given back is for other words or another count: the words that were put down stay put down.
    typed.give_back(7, 41, bob);
    typed.give_back(7, 40, ada);
    typed.give_back(8, 41, ada);
    assert!(!typed.claim(7, 41, ada, now), "the words that were typed are still typed");
    // The words that were not typed are typed when they are sent again.
    typed.give_back(7, 41, ada);
    assert!(typed.claim(7, 41, ada, now));
    // A Return after the words is part of what they are.
    assert_ne!(digest_of("Ada", true), digest_of("Ada", false));
    assert_ne!(digest_of("Ada", true), digest_of("Adam", true));
    assert_eq!(digest_of("Ada", true), digest_of("Ada", true));
}

#[test]
fn words_held_to_a_count_that_were_typed_are_told_typed_and_not_typed_again_while_the_agent_has_said_no_more() {
    let seat = seat();
    let written_at = seat.said();
    assert!(written_at > 0, "an agent that said something has a count");
    assert!(matches!(seat.say_if("use the second", written_at).as_slice(), [Reply::Ok]));
    assert!(!seat.typed().is_empty(), "the words were typed into the pane");
    // No word of that came back, the agent has said nothing since, and the words are sent again: told `Ok`, as the first time was, and not typed a second time.
    assert!(matches!(seat.say_if("use the second", written_at).as_slice(), [Reply::Ok]));
    assert!(seat.typed().is_empty(), "the words were not typed again");
    // Other words for the same question are another reply, and are typed.
    assert!(matches!(seat.say_if("use the third", written_at).as_slice(), [Reply::Ok]));
    assert!(!seat.typed().is_empty());

    // The agent went on and asks again in the very same words: what was written for the question before is refused by the count, and is not told typed; written for this one it is typed.
    seat.asks_again();
    let now = seat.said();
    assert!(now > written_at);
    match seat.say_if("use the third", written_at).as_slice() {
        [Reply::Error { message, .. }] => assert!(message.starts_with(wire::SAID_MOVED), "{message}"),
        other => panic!("words for the question before are refused, not {other:?}"),
    }
    assert!(seat.typed().is_empty());
    assert!(matches!(seat.say_if("use the third", now).as_slice(), [Reply::Ok]));
    assert!(!seat.typed().is_empty(), "the same words for the question that is asked now are typed");
}

#[test]
fn words_that_were_not_typed_because_the_program_had_ended_are_typed_when_they_are_sent_again() {
    let seat = seat();
    let written_at = seat.said();
    lock(&seat.server.pane(PANE).expect("the pane").inner).exited = Some(0);
    match seat.say_if("use the second", written_at).as_slice() {
        [Reply::Error { message, .. }] => assert_eq!(message, "the program in that pane has ended"),
        other => panic!("words for a program that has ended are refused in words, not {other:?}"),
    }
    assert!(seat.typed().is_empty(), "and nothing was typed");
    // The same words sent again are not taken for words that were typed: they were not.
    lock(&seat.server.pane(PANE).expect("the pane").inner).exited = None;
    assert!(matches!(seat.say_if("use the second", written_at).as_slice(), [Reply::Ok]));
    assert!(!seat.typed().is_empty(), "they are typed now");
}

#[test]
fn words_that_are_held_to_no_count_are_typed_each_time_they_are_sent() {
    let seat = seat();
    assert!(matches!(seat.say("use the second").as_slice(), [Reply::Ok]));
    assert!(!seat.typed().is_empty());
    assert!(matches!(seat.say("use the second").as_slice(), [Reply::Ok]));
    assert!(!seat.typed().is_empty(), "the same words, held to no count, are typed again: a person typed them, and meant them");
}
