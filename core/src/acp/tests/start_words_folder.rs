//! A start in a folder that is gone (b2227): the program is there and the folder is not, and what a Thread is told names the folder. Windows answers such a start with `the directory name
//! is invalid`, which was told as `cannot run cmd: part of the path is not a folder` and sent a person to look at the program; a Unix answers it with `No such file or directory`, as it does a
//! program that is not there, and the start was taken for one of an agent that is not installed (code 127). The program here is what every computer has (`cmd`, `sh`) and is really run,
//! and the folder is a name in a scratch folder that nothing made.

use super::*;
use std::sync::Arc;

/// A program that this computer has and that a start can begin: it is never reached, the folder fails the start first.
const PROGRAM: &str = if cfg!(windows) { "cmd" } else { "sh" };

/// A folder that is not there, and the words that every start in a folder says of it (`start_folder::is_folder`).
fn folder_that_is_gone(scratch: &crate::testkit::scratch::Scratch) -> (std::path::PathBuf, String) {
    let gone = scratch.create().join("work");
    let said = format!("{} is not a folder: it is not there", gone.display());
    (gone, said)
}

#[test]
fn a_start_in_a_folder_that_is_gone_says_the_folder_and_is_no_fault_of_the_program() {
    let scratch = crate::testkit::scratch::Scratch::new("start-words-folder");
    let (gone, said) = folder_that_is_gone(&scratch);
    let command = vec![PROGRAM.to_string()];
    let (tx, _rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let Err(error) = cli::start_agent(&command, &gone, &tx, &backlog) else { panic!("a start in a folder that is not there was made") };
    assert_eq!(crate::io_words::why(&error), said, "{error:?}");
    assert_ne!(error.kind(), std::io::ErrorKind::NotFound, "a start that fails for its folder is not one of a program that is not there");
    // What the Thread keeps behind Details, and the code that tells a program that is there from one that is not (127 is `not installed` on the card).
    let options = Options { command: command.clone(), name: Some("Agent".into()), ..chatty() };
    let (code, technical, events) = cli::spawn_failure_events(&options, PROGRAM, &error);
    assert_eq!(technical, format!("cursio: acp: cannot run {PROGRAM}: {said}"));
    assert_eq!(code, 126, "the program is there: {technical}");
    assert!(matches!(&events[2], chat::Event::Note { text, bad: false } if *text == technical), "what could not be run is behind Details: {events:?}");
}

#[test]
fn an_agent_that_is_begun_again_in_a_folder_that_is_gone_is_told_the_folder() {
    let scratch = crate::testkit::scratch::Scratch::new("start-words-folder-again");
    let (gone, said) = folder_that_is_gone(&scratch);
    let command = vec![PROGRAM.to_string()];
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let accounts = crate::testkit::scratch::fresh("start-words-folder-accounts");
    let own = |_: &str| false;
    let start = cli::Start { command: &command, cwd: &gone, omp_rpc: false, accounts: &accounts, own: &own, direct: true };
    let mut agent = None;
    let told = cli::restart_agent(&mut agent, &start, &tx, &rx, &backlog);
    assert!(agent.is_none(), "nothing was run");
    let Ev::Restarted(Err(words)) = told else { panic!("a start in a folder that is not there was told as one that went well") };
    assert_eq!(words, format!("cannot run {PROGRAM}: {said}"));
}

#[test]
fn a_sign_in_in_a_folder_that_is_gone_is_told_the_folder() {
    let scratch = crate::testkit::scratch::Scratch::new("start-words-folder-login");
    let (gone, said) = folder_that_is_gone(&scratch);
    let Err(words) = cli::run_login(&[PROGRAM.to_string()], None, &gone, &[], &[]) else { panic!("a sign-in in a folder that is not there was run") };
    assert_eq!(words, format!("cannot run {PROGRAM}: {said}"));
}
