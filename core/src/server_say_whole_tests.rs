//! A long prompt that is said to a pane arrives whole and once: for a program that takes pastes it is one paste with the Return after it, written by itself and not folded into the paste; for one that takes
//! none, every line end is one Return and the Return of the call follows. The panes are the server's test panes (no program, no terminal): what the pane's program would read is what the queue of the test
//! pane holds, byte for byte, which is what a stand-in that echoes its input would print.

use super::*;

/// Pane numbers of this file that no other test has (a pane's number is the key of stores that every test of the binary shares).
const TAKES_PASTES: u32 = 4960;
const TAKES_NONE: u32 = 4961;

/// A prompt of a few hundred kilobytes, a line for each step: words that are not ASCII in it, the line end of Windows at some places and the line feed at the others, and no line end at its last line.
fn long_prompt() -> String {
    let mut prompt = String::new();
    for step in 0..4000 {
        let end = if step % 7 == 0 { "\r\n" } else { "\n" };
        prompt.push_str(&format!("Step {step}: \u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}, read the file and say what it holds.{end}"));
    }
    prompt.push_str("The last line has no end.");
    prompt
}

/// What the program of pane `id` is given when `prompt` is said to it with the Return (`bracketed`: whether the program asked for pastes), once the call is answered: each piece that was written, in the order
/// that it was written in.
fn said_to(id: u32, bracketed: bool, prompt: &str) -> Vec<Vec<u8>> {
    let server = Server::new_test_server();
    let typed = server.add_test_shell(id);
    let pane = server.pane(id).expect("the pane");
    let (answer, answered) = mpsc::channel();
    server.say_on(&pane, bracketed, prompt, true, move |result| {
        let _ = answer.send(result);
    });
    match answered.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))) {
        Ok(result) => assert_eq!(result, Ok(()), "the call is answered when the Return is out"),
        Err(_) => panic!("the prompt was said and the call was never answered"),
    }
    typed.try_iter().collect()
}

/// The text of `prompt` as a program is given it: each line end is one Return, a Windows line end too.
fn as_returns(prompt: &str) -> String {
    prompt.replace("\r\n", "\n").replace('\n', "\r")
}

#[test]
fn a_long_prompt_to_a_program_that_takes_pastes_is_one_paste_and_the_return_is_written_after_it() {
    let prompt = long_prompt();
    assert!(prompt.len() > 200_000, "a prompt that no line of a command is: {} bytes", prompt.len());
    let pieces = said_to(TAKES_PASTES, true, &prompt);
    let sizes: Vec<usize> = pieces.iter().map(Vec::len).collect();
    assert_eq!(pieces.len(), 2, "the paste is one piece and the Return another, and nothing else is written: {sizes:?}");
    let pasted = format!("\x1b[200~{}\x1b[201~", as_returns(&prompt)).into_bytes();
    assert!(pieces[0] == pasted, "the whole text arrives inside one paste: {} bytes were said and {} arrived", pasted.len(), pieces[0].len());
    assert_eq!(pieces[1], b"\r", "the Return comes by itself, after the end of the paste");
}

#[test]
fn a_long_prompt_to_a_program_that_takes_no_pastes_arrives_whole_with_each_line_end_as_one_return_and_the_return_of_the_call_after_it() {
    let prompt = long_prompt();
    let pieces = said_to(TAKES_NONE, false, &prompt);
    let sizes: Vec<usize> = pieces.iter().map(Vec::len).collect();
    assert_eq!(pieces.len(), 2, "the text is one piece and the Return another, and nothing else is written: {sizes:?}");
    let typed = as_returns(&prompt).into_bytes();
    assert!(pieces[0] == typed, "the whole text arrives: {} bytes were said and {} arrived", typed.len(), pieces[0].len());
    assert_eq!(pieces[1], b"\r", "the Return of the call comes by itself, after the text");
}
