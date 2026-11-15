//! `cursio agent start --terminal --prompt`: a program in its own screen takes the first message in the line that starts it, as its card says the program
//! takes one (`VendorSpec::initial_prompt_flag`; a Task and a hand-over do as much, `handoff::terminal_with_prompt`), and the call returns at once. The
//! typed way, into a screen that has not begun to read, lost the message of a program that is slow to start. A program no card knows keeps that way.

use super::*;
use crate::os_socket::Stream as UnixStream;

/// A line to a real server of this process that has a Manager, pane 1, which is a Thread.
fn line_to_a_server_with_a_manager() -> Line {
    let server = crate::server::Server::new_test_server();
    let _manager = server.add_test_pane(1, None, "cursio", Some("omp"));
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    std::thread::spawn(move || server.serve(server_stream));
    Line::over(client_stream).unwrap()
}

fn request_for(command: &str) -> Launch {
    Launch { input: Some(format!("{command}\r")), parent_pane: Some(1), ..Launch::default() }
}

#[test]
fn claude_given_words_with_a_quote_and_a_line_break_is_started_with_them_as_one_word_of_its_line() {
    let line = terminal_start_with_prompt("claude", "say \"it's done\"\nthen stop").expect("claude takes a first message");
    assert_eq!(line, "claude 'say \"it'\\''s done\"\nthen stop'");
}

#[test]
fn each_card_that_says_how_its_program_takes_a_first_message_gets_it_that_way_and_no_other_card_does() {
    let mut with_flag = 0;
    for &vendor in crate::vendors::all() {
        let spec = vendor.spec();
        let program = spec.tui_binary;
        let line = terminal_start_with_prompt(program, "review the diff please");
        match spec.initial_prompt_flag {
            Some(flag) => {
                with_flag += 1;
                assert_eq!(line.as_deref(), Some(format!("{program} {flag}'review the diff please'").as_str()), "{program}");
            }
            None => assert_eq!(line, None, "{program} has no way to take one: it is typed to as before"),
        }
    }
    assert!(with_flag >= 6, "the cards that have the fact: {with_flag}");
    assert_eq!(terminal_start_with_prompt("opencode", "review the diff please").as_deref(), Some("opencode --prompt 'review the diff please'"));
    assert_eq!(terminal_start_with_prompt("gemini", "review the diff please").as_deref(), Some("gemini -i 'review the diff please'"));
}

#[test]
fn a_program_no_card_knows_and_a_line_that_is_more_than_a_program_keep_the_typed_way() {
    for command in ["mytool", "aider", "npx -y some-agent", "cd src && claude", "FOO=1 claude", "claude --resume", "claude --allowedTools Bash", "claude --model"] {
        assert_eq!(terminal_start_with_prompt(command, "review the diff please"), None, "{command}");
    }
}

#[test]
fn the_flags_that_stand_alone_and_the_model_that_a_start_adds_do_not_keep_the_first_message_out_of_the_line() {
    assert_eq!(
        terminal_start_with_prompt("claude --dangerously-skip-permissions", "review the diff please").as_deref(),
        Some("claude --dangerously-skip-permissions 'review the diff please'")
    );
    assert_eq!(terminal_start_with_prompt("claude --model sonnet", "review the diff please").as_deref(), Some("claude --model sonnet 'review the diff please'"));
    assert_eq!(
        terminal_start_with_prompt("/usr/local/bin/codex --model gpt-5", "review the diff please").as_deref(),
        Some("/usr/local/bin/codex --model gpt-5 'review the diff please'")
    );
}

#[test]
fn a_prompt_the_program_could_take_for_something_else_or_a_line_the_shell_could_lose_is_typed_as_before() {
    for prompt in ["", "   ", "doctor", "-p review the diff", "review\u{1b}[31m the diff", "review\rthe diff"] {
        assert_eq!(terminal_start_with_prompt("claude", prompt), None, "{prompt:?}");
    }
    let long = format!("review {}", "the diff ".repeat(200));
    assert_eq!(terminal_start_with_prompt("claude", &long), None, "a line of {} bytes is longer than a fresh shell holds", long.len());
    assert!(terminal_start_with_prompt("claude", "review the diff\twith care").is_some(), "a tab is a word's own");
}

#[test]
fn only_a_helper_that_is_no_thread_and_nobody_waits_for_and_runs_here_has_the_prompt_in_its_line() {
    assert_eq!(prompt_goes_in_the_line(false, false, true), cfg!(not(windows)));
    assert!(!prompt_goes_in_the_line(true, false, true), "a Thread has the file of `start_prompt`");
    assert!(!prompt_goes_in_the_line(false, true, true), "--wait waits for the answer, which the typed way has the means for");
    assert!(!prompt_goes_in_the_line(false, false, false), "another computer's shell is not known");
}

#[test]
fn the_line_that_is_typed_carries_the_senders_mark_and_a_person_s_own_words_as_they_were_said() {
    let mut line = line_to_a_server_with_a_manager();
    let mut request = request_for("claude");
    assert!(put_prompt_in_line(&mut line, &mut request, "claude", "review the diff\nand say what is wrong", Some(1)));
    assert_eq!(request.input.as_deref(), Some("claude '[cursio: from pane 1 (pane-1)] review the diff\nand say what is wrong'\r"));

    let mut request = request_for("claude");
    assert!(put_prompt_in_line(&mut line, &mut request, "claude", "review the diff and say what is wrong", None));
    assert_eq!(request.input.as_deref(), Some("claude 'review the diff and say what is wrong'\r"), "a command run by hand is no pane's word");
}

#[test]
fn an_unknown_program_is_left_with_the_line_it_had_and_the_prompt_is_typed_once_it_is_up() {
    let mut line = line_to_a_server_with_a_manager();
    let mut request = request_for("mytool");
    assert!(!put_prompt_in_line(&mut line, &mut request, "mytool", "review the diff please", Some(1)));
    assert_eq!(request.input.as_deref(), Some("mytool\r"));
}
