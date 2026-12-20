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
