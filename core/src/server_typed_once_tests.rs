//! Input that has an intent is carried out once for it (`server_typed_once`): the very same reply, sent again after a word back that was lost, to an agent that has said nothing since, is told `Ok` and is not typed a
//! second time; a second reply of the very same words that the person gives is another intent and is typed; and what has no intent is as it was.
//!
//! The server is a test server with one pane whose agent waits (no program, no terminal). The requests are given to `Server::handle` as a window's connection gives them, with no Return after the words so
//! that the word back is said at once, and what is typed into the pane is read from the channel that the test pane keeps for it.

use super::typed_once::{DONE_FOR, MOST_DONE, TypedOnce};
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

    /// Words held to the count `said`, as a window on another computer has them typed (the person's own, forced past the refusal that comes where the agent waits for them), as the reply that `intent` names.
    fn say_if(&self, text: &str, said: u64, intent: Option<u64>) -> Vec<Reply> {
        let request = Request::SayIf { pane: PANE, text: text.to_string(), enter: false, said, from: None, force: true, intent };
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
fn an_intent_is_carried_out_once_for_a_pane_and_a_count_and_any_other_is_carried_out() {
    let mut done = TypedOnce::default();
    let start = Instant::now();
    assert!(done.claim(7, 100, 41, start), "the first time it is carried out");
    assert!(!done.claim(7, 100, 41, start), "and the very same intent for the very same count is not, however soon");
    assert!(!done.claim(7, 100, 41, start + DONE_FOR - Duration::from_secs(1)), "nor until the time is over");
    // Another intent is another reply or press of the person's, though it be of the very same words: carried out. So is the same intent for another count, and in another pane.
    assert!(done.claim(7, 101, 41, start), "another intent is another thing that the person did");
    assert!(done.claim(7, 100, 42, start), "the same intent for another count is for another question");
    assert!(done.claim(8, 100, 41, start), "and in another pane it is another agent's");
    assert!(!done.claim(8, 100, 41, start), "which has it carried out now");
    // The time is over, and an agent that has not gone on in all that time is not waiting for the very same press.
    assert!(done.claim(7, 100, 41, start + DONE_FOR + Duration::from_secs(1)));
}

#[test]
fn the_memory_of_intents_is_short_and_lets_the_oldest_go_first() {
    let mut done = TypedOnce::default();
    let now = Instant::now();
    for intent in 0..MOST_DONE as u64 {
        assert!(done.claim(7, intent, 1, now));
    }
    assert!(!done.claim(7, MOST_DONE as u64 - 1, 1, now), "the latest is remembered");
    assert!(!done.claim(7, 0, 1, now), "and so is the first, while the list holds it");
    assert!(done.claim(7, MOST_DONE as u64, 1, now), "one more is carried out");
    assert!(done.claim(7, 0, 1, now), "and the oldest was let go to make room for it");
    assert!(!done.claim(7, MOST_DONE as u64, 1, now), "the newer ones are still there");
}

#[test]
fn an_input_that_was_not_carried_out_is_given_back_and_only_that() {
    let mut done = TypedOnce::default();
    let now = Instant::now();
    assert!(done.claim(7, 100, 41, now));
    // What was given back is another intent, another count or another pane: what was put down stays put down.
    done.give_back(7, 101, 41);
    done.give_back(7, 100, 40);
    done.give_back(8, 100, 41);
    assert!(!done.claim(7, 100, 41, now), "what was carried out is still carried out");
    // What was not carried out is carried out when it is sent again.
    done.give_back(7, 100, 41);
    assert!(done.claim(7, 100, 41, now));
}

#[test]
fn the_same_reply_sent_again_is_typed_once_and_a_second_reply_of_the_same_words_is_typed_again() {
    let seat = seat();
    let written_at = seat.said();
    assert!(written_at > 0, "an agent that said something has a count");
    assert!(matches!(seat.say_if("use the second", written_at, Some(1001)).as_slice(), [Reply::Ok]));
    assert!(!seat.typed().is_empty(), "the words were typed into the pane");
    // No word of that came back, the agent has said nothing since, and the very same reply is sent again, with the intent that it had: told `Ok`, as the first time was, and not typed a second time.
    assert!(matches!(seat.say_if("use the second", written_at, Some(1001)).as_slice(), [Reply::Ok]));
    assert!(seat.typed().is_empty(), "the reply was not typed again");
    // The person gives a second reply, in the very same words, to the very same question: that is another intent, and a thing that they meant. It is typed, and so is a third.
    assert!(matches!(seat.say_if("use the second", written_at, Some(1002)).as_slice(), [Reply::Ok]));
    assert!(!seat.typed().is_empty(), "two replies of the same words are two replies");
    assert!(matches!(seat.say_if("use the second", written_at, Some(1003)).as_slice(), [Reply::Ok]));
    assert!(!seat.typed().is_empty());
    // And each of them, sent again, is typed no more.
    for intent in [1001, 1002, 1003] {
        assert!(matches!(seat.say_if("use the second", written_at, Some(intent)).as_slice(), [Reply::Ok]));
        assert!(seat.typed().is_empty(), "the reply of the intent {intent} was typed once");
    }
}

#[test]
fn an_intent_is_held_to_the_count_it_was_sent_for_and_a_new_question_is_never_taken_for_a_reply_that_was_typed() {
    let seat = seat();
    let written_at = seat.said();
    assert!(matches!(seat.say_if("use the second", written_at, Some(1001)).as_slice(), [Reply::Ok]));
    assert!(!seat.typed().is_empty());
    // The agent went on and asks again in the very same words: what was written for the question before is refused by the count, with the intent that it had, and is not told typed.
    seat.asks_again();
    let now = seat.said();
    assert!(now > written_at);
    match seat.say_if("use the second", written_at, Some(1001)).as_slice() {
        [Reply::Error { message, .. }] => assert!(message.starts_with(wire::SAID_MOVED), "{message}"),
        other => panic!("words for the question before are refused, not {other:?}"),
    }
    assert!(seat.typed().is_empty());
    // A reply to the question that is asked now is typed, whatever its intent is: a new intent, and the same one for the count that it was not sent at before.
    assert!(matches!(seat.say_if("use the second", now, Some(1004)).as_slice(), [Reply::Ok]));
    assert!(!seat.typed().is_empty(), "the same words for the question that is asked now are typed");
    assert!(matches!(seat.say_if("use the second", now, Some(1001)).as_slice(), [Reply::Ok]));
    assert!(!seat.typed().is_empty(), "an intent that was carried out for the count before is not carried out for this one");
}

#[test]
fn words_that_were_not_typed_because_the_program_had_ended_are_typed_when_they_are_sent_again_with_the_intent_they_had() {
    let seat = seat();
    let written_at = seat.said();
    lock(&seat.server.pane(PANE).expect("the pane").inner).exited = Some(0);
    match seat.say_if("use the second", written_at, Some(1001)).as_slice() {
        [Reply::Error { message, .. }] => assert_eq!(message, "the program in that pane has ended"),
        other => panic!("words for a program that has ended are refused in words, not {other:?}"),
    }
    assert!(seat.typed().is_empty(), "and nothing was typed");
    // The same reply sent again is not taken for words that were typed: they were not.
    lock(&seat.server.pane(PANE).expect("the pane").inner).exited = None;
    assert!(matches!(seat.say_if("use the second", written_at, Some(1001)).as_slice(), [Reply::Ok]));
    assert!(!seat.typed().is_empty(), "they are typed now");
}

#[test]
fn words_that_have_no_intent_are_typed_each_time_they_are_sent_whether_or_not_they_are_held_to_a_count() {
    let seat = seat();
    let written_at = seat.said();
    for _ in 0..2 {
        assert!(matches!(seat.say_if("use the second", written_at, None).as_slice(), [Reply::Ok]));
        assert!(!seat.typed().is_empty(), "held to a count and with no intent, they are typed each time: nothing says that they are the same reply");
    }
    for _ in 0..2 {
        assert!(matches!(seat.say("use the second").as_slice(), [Reply::Ok]));
        assert!(!seat.typed().is_empty(), "the same words, held to no count, are typed again: a person typed them, and meant them");
    }
}
