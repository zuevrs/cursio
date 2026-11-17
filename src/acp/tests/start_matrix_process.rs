//! The start matrix where a program is really run, with the programs that Windows has to stand in for an agent (a file that is no program, `cmd`, a script of the kind that npm leaves): the cells whose
//! stand-ins elsewhere are Unix programs. What the start hears of them is what a Thread is told by, and that is put through the engine here. No agent is run.

#[cfg(windows)]
use super::*;
#[cfg(windows)]
use std::sync::Arc;

/// What a start hears of a program that was run, until it is gone: what it said on its output and on its error, and its end.
#[cfg(windows)]
fn heard_of(command: &[&str]) -> Vec<Ev> {
    heard_in_time(command).0
}

/// The same, and how long it was from the start of the program to the telling of its end.
#[cfg(windows)]
fn heard_in_time(command: &[&str]) -> (Vec<Ev>, Duration) {
    let command: Vec<String> = command.iter().map(|word| word.to_string()).collect();
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let began = std::time::Instant::now();
    let Ok(agent) = cli::start_agent(&command, &std::env::temp_dir(), &tx, &backlog) else {
        panic!("a program of this computer was not run");
    };
    let mut heard = Vec::new();
    let mut told_at = Duration::ZERO;
    while let Ok(ev) = rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))) {
        let gone = matches!(ev, Ev::Gone(_));
        heard.push(ev);
        if gone {
            told_at = began.elapsed();
            break;
        }
    }
    // What is said after its end is not heard, and its end is told once.
    while let Ok(ev) = rx.recv_timeout(crate::testkit::slack_for(Duration::from_millis(600))) {
        assert!(!matches!(ev, Ev::Gone(_)), "the end is told once: {heard:?}");
    }
    drop(agent);
    (heard, told_at)
}

/// The Thread of an agent that is told what a start heard, after its own start.
#[cfg(windows)]
fn told_by(heard: Vec<Ev>) -> Talk {
    let mut talk = Talk::new(Options { command: vec!["agentprog".into(), "acp".into()], name: Some("Agent".into()), ..chatty() });
    talk.ev(Ev::Start);
    for ev in heard {
        talk.ev(ev);
    }
    talk
}

/// The red words of a Thread, in the order they came.
#[cfg(windows)]
fn red_words(talk: &Talk) -> Vec<String> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.clone()) } else { None }).collect()
}

/// How many times a Thread was told that it is over.
#[cfg(windows)]
fn ends(talk: &Talk) -> usize {
    talk.chat.iter().filter(|event| matches!(event, chat::Event::Over)).count()
}

#[cfg(windows)]
#[test]
fn a_program_that_prints_its_usage_and_ends_is_told_with_the_first_it_printed_and_its_code_once() {
    let heard = heard_of(&["cmd", "/c", "echo error: unknown option>&2 & exit /b 2"]);
    assert!(matches!(heard.last(), Some(Ev::Gone(Some(2)))), "{heard:?}");
    assert!(heard.iter().any(|ev| matches!(ev, Ev::Log(line) if line.trim() == "error: unknown option")), "{heard:?}");
    let talk = told_by(heard);
    assert_eq!(red_words(&talk), ["the agent ended (exit code 2); the first it printed was: error: unknown option"], "{:?}", talk.chat);
    assert_eq!(ends(&talk), 1, "{:?}", talk.chat);
    assert_eq!(talk.restarts, 0);
}

/// A program that ends while a child of it still holds its pipes (a launcher that leaves what it started behind) is told gone with the end it had, and the Thread does
/// not wait for the child to let go.
#[cfg(windows)]
#[test]
fn a_program_that_ends_while_a_child_of_it_holds_its_pipes_is_told_gone_with_its_code_and_does_not_wait_for_the_child() {
    let (heard, told_at) = heard_in_time(&["cmd", "/c", "start /b ping -n 9 127.0.0.1 & exit /b 3"]);
    assert!(matches!(heard.last(), Some(Ev::Gone(Some(3)))), "{heard:?}");
    assert!(told_at < crate::testkit::slack_for(Duration::from_secs(4)), "the end was told after {told_at:?}, and the child held the pipes for about eight seconds: {heard:?}");
}

/// A script of the kind that npm leaves on Windows for an agent: a `.cmd` file, which the system runs through its command interpreter.
#[cfg(windows)]
#[test]
fn a_script_of_the_kind_that_npm_leaves_for_an_agent_is_told_when_it_prints_its_usage_and_ends_like_any_program() {
    // In a folder whose name has a space and a parenthesis in it, as the folder of a person with a name of two words has (`C:\Users\Some Person\AppData\Roaming\npm`).
    let scratch = crate::testkit::scratch::Scratch::new("start-matrix-shim");
    let folder = scratch.create().join("Some Person (work)");
    std::fs::create_dir_all(&folder).expect("a folder");
    let file = folder.join("agent.cmd");
    std::fs::write(&file, "@echo error: unknown option 1>&2\r\n@exit /b 2\r\n").expect("a script");
    let program = file.to_string_lossy().into_owned();
    let heard = heard_of(&[program.as_str()]);
    assert!(matches!(heard.last(), Some(Ev::Gone(Some(2)))), "{heard:?}");
    let talk = told_by(heard);
    assert_eq!(red_words(&talk), ["the agent ended (exit code 2); the first it printed was: error: unknown option"], "{:?}", talk.chat);
    assert_eq!(ends(&talk), 1, "{:?}", talk.chat);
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

#[cfg(windows)]
#[test]
fn a_program_that_is_not_on_this_computer_is_told_as_not_there_with_the_code_of_a_shell() {
    let program = "cursio-start-matrix-no-such-program".to_string();
    let (tx, _rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let Err(error) = cli::start_agent(std::slice::from_ref(&program), &std::env::temp_dir(), &tx, &backlog) else {
        panic!("a program that is not here was run");
    };
    let options = Options { command: vec![program.clone()], name: Some("Agent".into()), ..chatty() };
    let (code, technical, _) = cli::spawn_failure_events(&options, &program, &error);
    assert_eq!(code, 127, "{technical}");
    assert_eq!(technical, format!("cursio: acp: cannot run {program}: it is not there"));
}
