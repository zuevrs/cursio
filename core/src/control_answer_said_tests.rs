// `cursio answer PANE OPTION --label TEXT --said N`: the keys of an answer are pressed only while the agent in the pane has said as many times as the window had heard
// when the option was picked. The label of an offer tells a question from another that offers other things; it cannot tell it from the next question that the agent asks in the very
// same words with the very same offers, which is what a command that was held up on its way to another computer finds when it arrives. The count can (`PaneStatus::serial`: the
// server counts every word that an agent says to it). The server is a real one in this process, over a pair of sockets, and its pane shows what Claude Code draws for a permission;
// nothing is started, and what the pane would be typed is read from the channel that the test pane keeps for it.
use super::*;
use crate::os_socket::Stream as UnixStream;

/// The pane of the agent that asks, and the pane of one that has never said anything.
const ASKING: u32 = 3140;
const SILENT: u32 = 3141;

/// Claude Code's ask to run a command, as `menu`'s own tests have it: the cursor on the first of three offers.
const ASK: &str = "\
 Bash command

   cargo test --release
   Run the unit tests

 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and don't ask again for: cargo test:*
   3. No, and tell Claude what to do differently (esc)

 Esc to cancel
";

/// The server with the two panes, a conversation with it, and what is typed into each of the panes.
struct Seat {
    server: std::sync::Arc<crate::server::Server>,
    line: Line,
    asking: std::sync::mpsc::Receiver<Vec<u8>>,
    silent: std::sync::mpsc::Receiver<Vec<u8>>,
}

fn seat() -> Seat {
    let server = crate::server::Server::new_test_server();
    let asking = server.add_test_pane(ASKING, None, "claude", None);
    let silent = server.add_test_pane(SILENT, None, "claude", None);
    for pane in [ASKING, SILENT] {
        show(&server, pane);
    }
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(server_stream));
    let line = Line::over(client_stream).expect("the server greets");
    Seat { server, line, asking, silent }
}

/// The pane draws the ask, from the top of its screen.
fn show(server: &crate::server::Server, pane: u32) {
    server.feed_test_pane(pane, &format!("\x1b[2J\x1b[H{}", ASK.replace('\n', "\r\n")));
}

impl Seat {
    /// The agent says that it waits: one more word of its, whatever it is the same words as before.
    fn says(&self, state: AgentState) {
        self.server.say_test_pane(ASKING, state, Some("claude"), Some("Claude needs your permission to use Bash"));
    }

    /// How many times the agent has said anything, as the command reads it.
    fn said(&mut self) -> u64 {
        said_by(&mut self.line, ASKING).expect("the pane is listed")
    }

    /// What the pane of the agent shows, as the command reads it.
    fn screen(&mut self) -> String {
        match self.line.call(&Request::Read { pane: ASKING, lines: 0, marked: true }).expect("the server answers") {
            Reply::Text { text, .. } => text,
            other => panic!("a reading of the screen is not {other:?}"),
        }
    }

    /// What was typed into the pane since it was asked last.
    fn typed(rx: &std::sync::mpsc::Receiver<Vec<u8>>) -> Vec<Vec<u8>> {
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    }

    /// `cursio answer ASKING 1 --label Yes`, held to `said`, as a person's hand gives it.
    fn press(&mut self, said: Option<u64>) -> Done {
        answer_on(&mut self.line, ASKING, Some("1"), Some("Yes"), said, None)
    }

    /// `cursio send --force ASKING TEXT`, held to `said`: the words that a person gives in answer to what the agent asks, which is how a window on another computer says them (`--force`
    /// is the person's way past the refusal that comes where the agent waits for them).
    fn reply(&mut self, said: Option<u64>) -> Done {
        send_on(&mut self.line, ASKING, "use the second", true, said, None, false, true)
    }

    /// `cursio answer ASKING 1 --label Yes`, held to `said` and pressed once as the press that `intent` names (`--intent`).
    fn press_once(&mut self, said: Option<u64>, intent: Option<u64>) -> Done {
        answer_once_on(&mut self.line, ASKING, Some("1"), Some("Yes"), said, intent, None)
    }

    /// `cursio send --force ASKING TEXT`, held to `said` and typed once as the reply that `intent` names (`--intent`).
    fn reply_once(&mut self, said: Option<u64>, intent: Option<u64>) -> Done {
        send_once_on(&mut self.line, ASKING, "use the second", true, said, intent, None, false, true)
    }
}

#[test]
fn a_press_held_to_the_count_is_made_while_the_agent_has_said_no_more_and_is_refused_after_it_has_with_the_same_offers() {
    let mut seat = seat();
    seat.says(AgentState::Waiting);
    let picked_at = seat.said();
    assert!(picked_at > 0, "an agent that said something has a count");
    let first = seat.screen();

    // As it was picked: pressed, on the question that is there.
    assert_eq!(seat.press(Some(picked_at)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty(), "the keys of the first offer were pressed");

    // The agent was answered, went on, and asks the very same question again, with the very same offers on its screen.
    seat.says(AgentState::Working);
    show(&seat.server, ASKING);
    seat.says(AgentState::Waiting);
    let now = seat.said();
    assert!(now > picked_at, "every word that it says moves the count on, though the words are the same");
    assert_eq!(
        answering(&seat.screen(), Some("1"), Some("Yes")),
        answering(&first, Some("1"), Some("Yes")),
        "the label cannot tell the two questions apart: to a command that reads the screen the press is the same as the one before"
    );
    assert_eq!(seat.press(Some(picked_at)), Ok(1), "a press that was picked for the question before is refused");
    assert!(Seat::typed(&seat.asking).is_empty(), "and nothing was typed into the pane");

    // Picked for the question that is asked now, it is pressed; and with no count (the rail's press, and every press before this) it is held to the label alone, as it was.
    assert_eq!(seat.press(Some(now)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty());
    seat.says(AgentState::Working);
    show(&seat.server, ASKING);
    seat.says(AgentState::Waiting);
    assert_eq!(seat.press(None), Ok(0), "a press that says nothing of the count is pressed by what the screen has");
    assert!(!Seat::typed(&seat.asking).is_empty());
}

#[test]
fn an_agent_that_has_said_nothing_has_said_it_no_times_and_a_press_for_another_count_is_refused() {
    let mut seat = seat();
    assert_eq!(said_by(&mut seat.line, SILENT), Ok(0), "no word of an agent is the count 0");
    // Picked for an agent that had said nothing, and it has said nothing since: pressed.
    assert_eq!(answer_on(&mut seat.line, SILENT, Some("1"), Some("Yes"), Some(0), None), Ok(0));
    assert!(!Seat::typed(&seat.silent).is_empty());
    // Picked for an agent that had said something, where this one has said nothing: it is another that asks, or the same after the server was started again.
    assert_eq!(answer_on(&mut seat.line, SILENT, Some("1"), Some("Yes"), Some(7), None), Ok(1));
    assert!(Seat::typed(&seat.silent).is_empty());
    // And a pane that the server has not is none that anything is pressed in, whatever count was picked.
    assert!(said_by(&mut seat.line, 99_999).is_err());
}

#[test]
fn a_count_that_a_server_tells_is_the_count_of_that_server_and_of_no_other() {
    let (one, other) = (0x1111_2222_3333_4444, 0x5555_6666_7777_8888);
    // The same count, as two servers tell it, is not the same number, and each takes back the one that it told.
    assert_ne!(said_token(one, 7), said_token(other, 7));
    assert_eq!(said_here(one, said_token(one, 7)), Some(7));
    assert_eq!(said_here(other, said_token(other, 7)), Some(7));
    // What one server told is not the count of the other, whatever the number: nothing is typed for a question of another server.
    assert_eq!(said_here(other, said_token(one, 7)), None);
    // A bare count is what a Cursio that told none, or a person with one from an older build, says: held as it always was.
    assert_eq!(said_here(one, 7), Some(7));
    // A server that says none of its own tells the bare count and takes only that, and one that is told by a server takes it only from that.
    assert_eq!((said_token(0, 7), said_here(0, 7), said_here(0, said_token(one, 7))), (7, Some(7), None));
    // The count 0 is told as well, and read back as it was.
    assert_eq!(said_here(one, said_token(one, 0)), Some(0));
}

#[test]
fn a_count_told_by_the_server_that_was_before_is_not_held_by_the_server_that_took_its_place_in_the_same_pane_at_the_same_count() {
    // A computer's server was started again, or the same name reaches another computer now: the pane has the same number, and its agent has said as many things.
    let mut before = seat();
    before.says(AgentState::Waiting);
    let (told_by, was) = (before.line.server_id(), before.said());
    let told = said_token(told_by, was);
    // The servers are made of the clock, one after the other.
    std::thread::sleep(Duration::from_millis(2));
    let mut after = seat();
    after.says(AgentState::Waiting);
    let is = after.said();
    assert_eq!(is, was, "the pane and its count are the same on both");
    assert_ne!(after.line.server_id(), told_by, "and the servers are two");

    // What the one told is not the count of the other: the command is told so, and types nothing.
    assert_eq!(said_on(&after.line, Some(told)), Err(()));
    assert!(Seat::typed(&after.asking).is_empty());
    // The one that told it takes it back, as it was; the other takes its own; and a bare count, or none, is held as it always was.
    let own = said_token(after.line.server_id(), is);
    assert_eq!(said_on(&before.line, Some(told)), Ok(Some(was)));
    assert_eq!(said_on(&after.line, Some(own)), Ok(Some(is)));
    assert_eq!(said_on(&after.line, Some(is)), Ok(Some(is)));
    assert_eq!(said_on(&after.line, None), Ok(None));
    // Held to its own count, the press goes through the server as it did.
    let held = said_on(&after.line, Some(own)).expect("the server's own count is its own");
    assert_eq!(after.press(held), Ok(0));
    assert!(!Seat::typed(&after.asking).is_empty());
}

#[test]
fn ps_tells_the_count_of_an_agent_with_the_number_of_its_server_and_none_for_one_that_has_said_nothing() {
    let mut seat = seat();
    seat.says(AgentState::Waiting);
    let (server, serial) = (seat.line.server_id(), seat.said());
    let mut rows = json(&panes_of(&mut seat.line).expect("the server lists its panes"));
    tell_server(&mut rows, server);
    let said = |pane: u32| rows.as_array().and_then(|rows| rows.iter().find(|row| row["pane"] == json!(pane))).map(|row| row["said"].clone());
    assert_eq!(said(ASKING), Some(json!(said_token(server, serial))));
    assert_eq!(said(SILENT), Some(Value::Null), "an agent that has said nothing has no count to tell");
    // What a window gives back for it is the count that the agent had said, for this server.
    assert_eq!(said_here(server, said_token(server, serial)), Some(serial));
}

/// What `ps --json` says of the pane `pane` in `rows`, under `once`.
fn once_in(rows: &Value, pane: u32) -> Option<Value> {
    rows.as_array().and_then(|rows| rows.iter().find(|row| row["pane"] == json!(pane))).map(|row| row["once"].clone())
}

#[test]
fn ps_tells_in_every_row_whether_the_server_carries_input_out_once_for_an_intent() {
    let mut seat = seat();
    seat.says(AgentState::Waiting);
    let mut rows = json(&panes_of(&mut seat.line).expect("the server lists its panes"));
    assert_eq!(once_in(&rows, ASKING), Some(Value::Null), "the rows say nothing of it until the command tells it");
    // The server of this build says the word, and the command tells it of every pane, the one that asks and the one that has said nothing.
    tell_once(&mut rows, seat.line.serves(crate::wire::READS_INPUT_ONCE));
    assert_eq!((once_in(&rows, ASKING), once_in(&rows, SILENT)), (Some(json!(true)), Some(json!(true))));
    // One that does not say it is told as `false`, so a window never sends an intent to it.
    tell_once(&mut rows, false);
    assert_eq!((once_in(&rows, ASKING), once_in(&rows, SILENT)), (Some(json!(false)), Some(json!(false))));
}

#[test]
fn what_asks_nothing_or_asks_something_else_is_refused_for_that_before_the_count_is_asked() {
    let mut seat = seat();
    seat.says(AgentState::Waiting);
    let picked_at = seat.said();
    // The offer that was picked is not the one there: the label says so, and the count is not looked at.
    assert_eq!(answer_on(&mut seat.line, ASKING, Some("1"), Some("Yes, once"), Some(picked_at), None), Ok(1));
    // The screen asks nothing any more.
    seat.server.feed_test_pane(ASKING, "\x1b[2J\x1b[H$ ");
    assert_eq!(seat.press(Some(picked_at)), Ok(1));
    assert!(Seat::typed(&seat.asking).is_empty());
}

#[test]
fn the_count_is_a_number_of_an_option_that_is_picked_and_is_read_where_the_other_words_are() {
    let words = |items: &[&str]| items.iter().map(|item| item.to_string()).collect::<Vec<String>>();
    let parsed = Args::read(&words(&["--label", "Yes", "--said", "12", "7", "1"]), &[], &["--label", "--said"]).unwrap();
    assert_eq!((parsed.option(&["--said"]), parsed.option(&["--label"]), parsed.words.as_slice()), (Some("12"), Some("Yes"), ["7".to_string(), "1".to_string()].as_slice()));
    // A Cursio from before the word refuses it, and presses nothing: what a window that holds a press to a question relies on.
    assert_eq!(Args::read(&words(&["--said", "12", "7", "1"]), &[], &["--label"]).err().as_deref(), Some("--said is not an option of this command"));
    // What is wrong with it is said before any server is asked, and no pane is pressed in.
    assert_eq!(answer(&words(&["7", "1", "--said", "x"])), Err("--said wants a number, not x".to_string()));
    assert_eq!(answer(&words(&["7", "1", "--said", "-1"])), Err("--said wants a number, not -1".to_string()));
    assert_eq!(answer(&words(&["7", "--said", "3"])), Err("--said goes with an option: cursio answer PANE OPTION --said N".to_string()));
    assert_eq!(answer(&words(&["7", "1", "--said"])), Err("--said wants a value".to_string()));
}

#[test]
fn words_held_to_the_count_are_typed_while_the_agent_has_said_no_more_and_are_not_after_it_has() {
    let mut seat = seat();
    seat.says(AgentState::Waiting);
    let written_at = seat.said();
    assert!(written_at > 0, "an agent that said something has a count");

    // As they were written: the agent waits for its person, the words are the person's reply, and they are typed.
    assert_eq!(seat.reply(Some(written_at)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty(), "the words were typed into the pane");

    // The agent was answered, went on, and asks again in the very same words: what was written for the question before is not typed in answer to this one, which is also what a reply
    // that was sent again, because no word of the first came back, finds when the first got there.
    seat.says(AgentState::Working);
    seat.says(AgentState::Waiting);
    let now = seat.said();
    assert!(now > written_at, "every word that it says moves the count on, though the words are the same");
    assert_eq!(seat.reply(Some(written_at)), Ok(1), "words that were written for the question before are refused");
    assert!(Seat::typed(&seat.asking).is_empty(), "and nothing was typed");

    // Written for the question that is asked now, they are typed; and with no count they are typed as they always were.
    assert_eq!(seat.reply(Some(now)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty());
    assert_eq!(seat.reply(None), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty());
}

/// Mended to the NEW fact (it stood as `words_sent_again_for_the_same_count_are_told_typed_and_typed_once_while_the_keys_of_a_press_are_pressed_each_time`): what is carried out once is a reply or a press of an
/// intent, which the sender makes for each thing that a person does and sends again unchanged for as long as it is that same thing. The same words for the same count are no longer taken for the same reply: two
/// replies of the very same words that a person gives are both typed, and so are the keys of two presses.
#[test]
fn a_reply_or_a_press_that_is_sent_again_with_the_intent_it_had_is_carried_out_once_and_any_other_is_carried_out() {
    let mut seat = seat();
    seat.says(AgentState::Waiting);
    let written_at = seat.said();

    // The words were typed and no word of that came back, so they are sent again with the intent that they had, and the agent has said nothing since: they are told typed, as the first time was, and are not typed twice.
    assert_eq!(seat.reply_once(Some(written_at), Some(11)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty(), "the words were typed into the pane");
    assert_eq!(seat.reply_once(Some(written_at), Some(11)), Ok(0), "told that they were typed");
    assert!(Seat::typed(&seat.asking).is_empty(), "and not typed a second time");
    // The person gives the very same words again for the very same question: that is another reply, with another intent, and it is meant.
    assert_eq!(seat.reply_once(Some(written_at), Some(12)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty(), "a second reply of the same words is typed");
    // Words that are held to no count, or to a count and no intent, are typed as they always were, each time they are sent.
    assert_eq!(seat.reply(None), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty());
    for _ in 0..2 {
        assert_eq!(seat.reply(Some(written_at)), Ok(0));
        assert!(!Seat::typed(&seat.asking).is_empty(), "no intent, no memory of them: nothing says that they are the same reply");
    }

    // The agent went on and asks again in the very same words: the same words for the question that is asked now are typed.
    seat.says(AgentState::Working);
    seat.says(AgentState::Waiting);
    let now = seat.said();
    assert_eq!(seat.reply_once(Some(now), Some(13)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty(), "words for another count are for another question");

    // The keys of a press are carried out once for their intent: sent again with it, they are told pressed and are not pressed twice; a box that is ticked and ticked again is another press, and is pressed.
    assert_eq!(seat.press_once(Some(now), Some(21)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty());
    assert_eq!(seat.press_once(Some(now), Some(21)), Ok(0), "told that it was pressed");
    assert!(Seat::typed(&seat.asking).is_empty(), "and not pressed a second time: no word of the first came back");
    assert_eq!(seat.press_once(Some(now), Some(22)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty(), "the same press for the same count, made again by the person, is pressed");
    // A press that carries no intent is pressed each time, as it always was.
    for _ in 0..2 {
        assert_eq!(seat.press(Some(now)), Ok(0));
        assert!(!Seat::typed(&seat.asking).is_empty());
    }
}

#[test]
fn an_intent_is_held_to_the_count_so_what_is_sent_again_for_the_question_before_is_refused_and_the_next_question_is_free_of_it() {
    let mut seat = seat();
    seat.says(AgentState::Waiting);
    let picked_at = seat.said();
    assert_eq!(seat.press_once(Some(picked_at), Some(31)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty());
    assert_eq!(seat.reply_once(Some(picked_at), Some(32)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty());

    // The agent was answered, went on, and asks the very same question again, with the same offers on its screen. What is sent again with its intent is for the question before: refused for the count, and not told done.
    seat.says(AgentState::Working);
    show(&seat.server, ASKING);
    seat.says(AgentState::Waiting);
    let now = seat.said();
    assert!(now > picked_at);
    assert_eq!(seat.press_once(Some(picked_at), Some(31)), Ok(1), "refused for the count: exit 1, and nothing was pressed");
    assert_eq!(seat.reply_once(Some(picked_at), Some(32)), Ok(1), "refused for the count: exit 1, and nothing was typed");
    assert!(Seat::typed(&seat.asking).is_empty());

    // The same intents for the question that is asked now are pressed and typed: an intent was carried out for a count, and another count is another question.
    assert_eq!(seat.press_once(Some(now), Some(31)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty());
    assert_eq!(seat.reply_once(Some(now), Some(32)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty());
}

#[test]
fn an_intent_that_was_not_carried_out_because_the_pane_asks_nothing_is_not_used_up() {
    let mut seat = seat();
    seat.says(AgentState::Waiting);
    let picked_at = seat.said();
    // The screen asks nothing any more: refused before the server is asked, so the intent is not put down.
    seat.server.feed_test_pane(ASKING, "\x1b[2J\x1b[H$ ");
    assert_eq!(seat.press_once(Some(picked_at), Some(41)), Ok(1));
    assert!(Seat::typed(&seat.asking).is_empty());
    // The same press, sent again with the same intent once it asks again, is pressed: it was not.
    show(&seat.server, ASKING);
    assert_eq!(seat.press_once(Some(picked_at), Some(41)), Ok(0));
    assert!(!Seat::typed(&seat.asking).is_empty(), "it is pressed the first time that it can be");
}

#[test]
fn a_pane_that_the_server_has_not_is_no_pane_that_words_are_typed_in_whatever_count_they_were_written_at() {
    let mut seat = seat();
    assert!(send_on(&mut seat.line, 99_999, "hello", true, Some(0), None, false, true).is_err());
    // A pane that has said nothing has said it no times: words written for that are typed, and words written for another count are not. (Its screen shows a question, so the words are
    // forced as a person's own are.)
    assert_eq!(send_on(&mut seat.line, SILENT, "hello", true, Some(0), None, false, true), Ok(0));
    assert!(!Seat::typed(&seat.silent).is_empty());
    assert_eq!(send_on(&mut seat.line, SILENT, "hello", true, Some(7), None, false, true), Ok(1));
    assert!(Seat::typed(&seat.silent).is_empty());
}

#[test]
fn the_count_of_a_reply_is_read_where_the_other_words_are_and_what_is_wrong_with_it_is_said_before_a_server_is_asked() {
    let words = |items: &[&str]| items.iter().map(|item| item.to_string()).collect::<Vec<String>>();
    let parsed = Args::read(&words(&["--force", "--said", "12", "--", "7", "--said", "yes"]), &["--no-enter", "--force"], &["--when", "--said"]).unwrap();
    assert_eq!(
        (parsed.option(&["--said"]), parsed.flag(&["--force"]), parsed.words.as_slice()),
        (Some("12"), true, ["7".to_string(), "--said".to_string(), "yes".to_string()].as_slice()),
        "after the `--` everything is text, `--said` too"
    );
    // A Cursio from before the word refuses it, and types nothing: what a window that holds a reply to its question relies on.
    assert_eq!(Args::read(&words(&["--said", "12", "7", "hi"]), &["--no-enter", "--force"], &["--when"]).err().as_deref(), Some("--said is not an option of this command"));
    // What is wrong with it is said before any server is asked, and nothing is typed anywhere.
    assert_eq!(send(&words(&["--said", "x", "7", "hi"])), Err("--said wants a number, not x".to_string()));
    assert_eq!(send(&words(&["--said", "-1", "7", "hi"])), Err("--said wants a number, not -1".to_string()));
    assert_eq!(send(&words(&["7", "hi", "--said"])), Err("--said wants a value".to_string()));
}

#[test]
fn the_intent_of_a_reply_or_a_press_is_read_where_the_other_words_are_goes_with_the_count_and_what_is_wrong_with_it_is_said_before_a_server_is_asked() {
    let words = |items: &[&str]| items.iter().map(|item| item.to_string()).collect::<Vec<String>>();
    let parsed = Args::read(&words(&["--force", "--said", "12", "--intent", "99", "--", "7", "--intent", "yes"]), &["--no-enter", "--force"], &["--when", "--said", "--intent"]).unwrap();
    assert_eq!(
        (parsed.option(&["--intent"]), parsed.words.as_slice()),
        (Some("99"), ["7".to_string(), "--intent".to_string(), "yes".to_string()].as_slice()),
        "after the `--` everything is text, `--intent` too"
    );
    // A Cursio from before the word refuses it, and types nothing: what a window that sends a reply again with the intent that it had relies on.
    assert_eq!(Args::read(&words(&["--said", "12", "--intent", "99", "7", "hi"]), &["--no-enter", "--force"], &["--when", "--said"]).err().as_deref(), Some("--intent is not an option of this command"));
    // What is wrong with it is said before any server is asked, and nothing is typed or pressed anywhere.
    assert_eq!(send(&words(&["--said", "12", "--intent", "x", "7", "hi"])), Err("--intent wants a number, not x".to_string()));
    assert_eq!(send(&words(&["--said", "12", "--intent", "-1", "7", "hi"])), Err("--intent wants a number, not -1".to_string()));
    assert_eq!(send(&words(&["--said", "12", "7", "hi", "--intent"])), Err("--intent wants a value".to_string()));
    assert_eq!(send(&words(&["--intent", "5", "7", "hi"])), Err("--intent goes with --said: cursio send --said N --intent I PANE TEXT".to_string()));
    assert_eq!(answer(&words(&["7", "1", "--said", "3", "--intent", "x"])), Err("--intent wants a number, not x".to_string()));
    assert_eq!(answer(&words(&["7", "1", "--intent", "5"])), Err("--intent goes with --said: cursio answer PANE OPTION --said N --intent I".to_string()));
}

#[test]
fn input_held_to_a_count_is_refused_by_the_server_that_types_it_whatever_the_command_read_before() {
    let mut seat = seat();
    seat.says(AgentState::Waiting);
    let written_at = seat.said();
    // The agent goes on, and asks again in the very same words, after the count that the request carries was read and before the server decides: the request is held to the count where it is
    // decided, so no look of the command's own first can be stale. Both the words and the keys of an answer are held so.
    seat.says(AgentState::Working);
    seat.says(AgentState::Waiting);
    for request in [
        Request::SayIf { pane: ASKING, text: "use the second".into(), enter: true, said: written_at, from: None, force: true, intent: None },
        Request::KeysIf { pane: ASKING, keys: vec!["1".into(), "enter".into()], said: written_at, from: None, force: true, intent: None },
    ] {
        match seat.line.call(&request).expect("the server answers") {
            Reply::Error { message, .. } => assert!(message.starts_with(crate::wire::SAID_MOVED), "{message}"),
            other => panic!("input that was written for the question before is refused, not {other:?}"),
        }
        assert!(Seat::typed(&seat.asking).is_empty(), "and nothing was typed: {request:?}");
    }
    // Written for what is asked now, the words are typed, forced as a person's answer is.
    let now = seat.said();
    let typed = seat
        .line
        .call(&Request::SayIf { pane: ASKING, text: "use the second".into(), enter: true, said: now, from: None, force: true, intent: None })
        .expect("the server answers");
    assert!(matches!(typed, Reply::Ok), "{typed:?}");
    assert!(!Seat::typed(&seat.asking).is_empty(), "the words were typed into the pane");
    // Forced words with no count at all are not made by a window (a reply with no identity goes plain, and the guard refuses it where the agent waits): the plain request is as it was.
    let plain = seat
        .line
        .call(&Request::Say { pane: ASKING, text: "use the second".into(), enter: true, from: None, when_idle: false, force: false })
        .expect("the server answers");
    assert!(matches!(plain, Reply::Error { ref message, .. } if message.starts_with("refused")), "{plain:?}");
    assert!(Seat::typed(&seat.asking).is_empty());
}

#[test]
fn what_the_server_says_to_held_input_is_typed_or_refused_for_the_count_or_wrong_and_an_older_server_is_told_in_words_that_name_the_flag() {
    assert_eq!(held_input_typed(Reply::Ok), Ok(true));
    let moved = format!("{}: pane 3 has said something since it was written", crate::wire::SAID_MOVED);
    assert_eq!(held_input_typed(Reply::Error { pane: Some(3), message: moved }), Ok(false), "a refusal for the count is no failure: nothing was typed");
    let other = "refused: the user is typing in that pane".to_string();
    assert_eq!(held_input_typed(Reply::Error { pane: Some(3), message: other.clone() }), Err(other), "any other word of the server is what went wrong");
    assert!(held_input_typed(Reply::Text { pane: 3, text: String::new() }).is_err(), "and an answer that is no answer to it is wrong");
    // A window on another computer tells a server that cannot hold input from the other failures of its command by the flag that the words name: nothing was typed, and it is not tried again without.
    assert!(OLDER_SERVER_FOR_SAID.contains("--said"), "{OLDER_SERVER_FOR_SAID}");
}
