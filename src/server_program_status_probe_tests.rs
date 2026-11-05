//! The round trip of the probe `OSC 7501 ; ? ST` in a pane, through the code that a real pane's reader runs (`PaneInner::parse_output`, then `answer`,
//! which writes what the terminal asks to write into the pane's input, then `hear_output`): a stand-in program prints the question into its output
//! and reads its answer from the input that a test holds. No program is started and no pty is opened (the pane's terminal needs none), and no agent
//! runs; the stand-in's name is made up.

use super::program_voice_tests::{b64, rail, s, say};
use super::*;
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// A pane's number is the key of stores that every test of the binary shares, so these are unusual ones.
const PANE: u32 = 4781;

/// A server with one pane that has no pty, the input of that pane as a program would read it, and the time that the test says it is.
fn pane_with_input(id: u32) -> (Arc<Server>, Arc<Pane>, Receiver<Vec<u8>>, Instant) {
    let server = Server::new_test_server();
    let input = server.add_test_pane(id, None, "stand-in", None);
    let pane = server.pane(id).expect("the pane");
    let start = Instant::now();
    {
        let mut inner = lock(&pane.inner);
        inner.voice.clock = Some(start);
        inner.taps.clock = Some(start);
    }
    (server, pane, input, start)
}

/// What the pane's reader does with a read of `bytes`, in its order: the terminal takes them and says what it wants written, the program is
/// answered, and the reports in them are heard.
fn read_pane(server: &Server, pane: &Pane, bytes: &[u8]) {
    let mut guard = lock(&pane.inner);
    let inner = &mut *guard;
    inner.parse_output(bytes);
    answer(server, pane, inner);
    server.hear_output(pane, inner, bytes);
}

/// Everything that is waiting in the program's input.
fn input_of(input: &Receiver<Vec<u8>>) -> Vec<Vec<u8>> {
    std::iter::from_fn(|| input.try_recv().ok()).collect()
}

#[test]
fn a_stand_in_that_asks_is_answered_in_its_own_input_with_the_line_of_the_spec_and_then_says_its_state() {
    let (server, pane, input, start) = pane_with_input(PANE);
    // It asks the way Claude Code does, and says nothing until it is answered.
    read_pane(&server, &pane, b"\x1b]7501;?\x1b\\");
    assert_eq!(input_of(&input), vec![crate::program_status::PROBE_REPLY.as_bytes().to_vec()], "one answer and nothing else");
    assert_eq!(rail(&pane), None, "a question moves nothing on the rail");
    assert_eq!(lock(&pane.inner).last_status_source, None, "a question is no word");
    // Answered, it says what it does.
    say(&server, &pane, start + s(1), &format!("state=working:app=stand-in:msg={}", b64("Compiling")));
    assert_eq!(rail(&pane).map(|(state, line, ..)| (state, line)), Some((AgentState::Working, "Compiling".into())));
    assert!(input_of(&input).is_empty(), "a report is not answered: the terminal writes nothing back for it");
}

#[test]
fn the_answer_holds_nothing_of_what_the_program_said_and_a_bell_ends_the_question_as_well() {
    let (server, pane, input, start) = pane_with_input(PANE + 1);
    say(
        &server,
        &pane,
        start,
        &format!("state=working:app=secret-app:title={}:msg={}", b64("secret title"), b64("the secret plan")),
    );
    read_pane(&server, &pane, b"\x1b]7501;?\x07");
    let answers = input_of(&input);
    assert_eq!(answers, vec![crate::program_status::PROBE_REPLY.as_bytes().to_vec()]);
    let text = String::from_utf8_lossy(&answers[0]).to_lowercase();
    assert!(!text.contains("secret") && !text.contains("compil") && !text.contains("stand"), "{text:?}");
}

#[test]
fn a_question_cut_in_two_reads_is_answered_once_and_one_in_the_middle_of_other_output_is_found() {
    let (server, pane, input, _) = pane_with_input(PANE + 2);
    read_pane(&server, &pane, b"$ build\r\n\x1b]75");
    read_pane(&server, &pane, b"01;");
    assert!(input_of(&input).is_empty(), "not asked yet");
    read_pane(&server, &pane, b"?\x07 done\r\n");
    assert_eq!(input_of(&input).len(), 1);
}

#[test]
fn a_stand_in_that_asks_in_a_loop_is_answered_four_times_at_once_and_four_a_second_after() {
    let (server, pane, input, start) = pane_with_input(PANE + 3);
    let loop_of_a_thousand: Vec<u8> = b"\x1b]7501;?\x07".repeat(1000);
    read_pane(&server, &pane, &loop_of_a_thousand);
    assert_eq!(input_of(&input).len(), 4, "a thousand questions in one read are four answers");
    // A second later the pane has four more to give, and only four.
    lock(&pane.inner).taps.clock = Some(start + s(1));
    read_pane(&server, &pane, &loop_of_a_thousand);
    assert_eq!(input_of(&input).len(), 4);
    // Half a second on is two.
    lock(&pane.inner).taps.clock = Some(start + s(1) + Duration::from_millis(500));
    read_pane(&server, &pane, &loop_of_a_thousand);
    assert_eq!(input_of(&input).len(), 2);
}

#[test]
fn the_question_is_answered_for_a_pane_that_a_person_typed_a_shell_in_as_for_one_that_runs_an_agent() {
    // The terminal is the same in both: the answer is for the program that asked, whoever started it, and a shell that prints the question
    // (a script of the person's) is answered once like any other.
    let server = Server::new_test_server();
    let input = server.add_test_shell(PANE + 4);
    let pane = server.pane(PANE + 4).expect("the pane");
    read_pane(&server, &pane, b"\x1b]7501;?\x07");
    assert_eq!(input_of(&input).len(), 1);
}
