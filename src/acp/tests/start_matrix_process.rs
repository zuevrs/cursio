//! The start matrix where a program is really run, with the programs that Windows has to stand in for an agent (a file that is no program, `cmd`): the cells whose
//! stand-ins elsewhere are Unix programs. What the start hears of them is what a Thread is told by, and that is put through the engine here. No agent is run.

#[cfg(windows)]
use super::*;
#[cfg(windows)]
use std::sync::Arc;

/// What a start hears of a program that was run, until it is gone: what it said on its output and on its error, and its end.
#[cfg(windows)]
fn heard_of(command: &[&str]) -> Vec<Ev> {
    let command: Vec<String> = command.iter().map(|word| word.to_string()).collect();
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let Ok(agent) = cli::start_agent(&command, &std::env::temp_dir(), &tx, &backlog) else {
        panic!("a program of this computer was not run");
    };
    let mut heard = Vec::new();
    while let Ok(ev) = rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))) {
        let gone = matches!(ev, Ev::Gone(_));
        heard.push(ev);
        if gone {
            break;
        }
    }
    // What is said after its end is not heard, and its end is told once.
    while let Ok(ev) = rx.recv_timeout(Duration::from_millis(600)) {
        assert!(!matches!(ev, Ev::Gone(_)), "the end is told once: {heard:?}");
    }
    drop(agent);
    heard
}

#[cfg(windows)]
#[test]
fn a_program_that_prints_its_usage_and_ends_is_told_with_the_first_it_printed_and_its_code_once() {
    let heard = heard_of(&["cmd", "/c", "echo error: unknown option>&2 & exit /b 2"]);
    assert!(matches!(heard.last(), Some(Ev::Gone(Some(2)))), "{heard:?}");
    assert!(heard.iter().any(|ev| matches!(ev, Ev::Log(line) if line.trim() == "error: unknown option")), "{heard:?}");
    let mut talk = Talk::new(Options { command: vec!["agentprog".into(), "acp".into()], name: Some("Agent".into()), ..chatty() });
    talk.ev(Ev::Start);
    for ev in heard {
        talk.ev(ev);
    }
    let words: Vec<String> = talk.chat.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.clone()) } else { None }).collect();
    assert_eq!(words, ["the agent ended (exit code 2); the first it printed was: error: unknown option"], "{:?}", talk.chat);
    assert_eq!(talk.chat.iter().filter(|event| matches!(event, chat::Event::Over)).count(), 1, "{:?}", talk.chat);
    assert_eq!(talk.restarts, 0);
}

#[cfg(windows)]
#[test]
fn a_file_that_is_no_program_is_told_in_words_with_the_name_of_the_file_and_no_template_of_the_system() {
    let scratch = crate::testkit::scratch::Scratch::new("start-matrix-no-program");
    let file = scratch.create().join("agent.exe");
    std::fs::write(&file, "this is text and no program").expect("a file");
    let program = file.to_string_lossy().into_owned();
    let (tx, _rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let Err(error) = cli::start_agent(std::slice::from_ref(&program), &std::env::temp_dir(), &tx, &backlog) else {
        panic!("a file of text was run");
    };
    let options = Options { command: vec![program.clone()], name: Some("Agent".into()), ..chatty() };
    let (code, technical, events) = cli::spawn_failure_events(&options, &program, &error);
    assert_eq!(code, 126, "a file that is there and is no program is not one that is not installed: {technical}");
    assert!(technical.starts_with(&format!("cursio: acp: cannot run {program}: ")), "{technical}");
    assert!(!technical.contains("%1"), "a place that the system leaves for the name of the file is no words for a person: {technical}");
    assert!(!technical.contains("os error"), "{technical}");
    assert!(matches!(&events[2], chat::Event::Note { text, bad: false } if *text == technical), "what could not be run is behind Details: {events:?}");
}
