//! The sites that say `cannot run PROGRAM: WHY` where the agent's program could not be run (b2245), pinned as `start_matrix_process.rs` pins the one that a Thread's first start
//! says: a real Windows process, a file that is no program, and a program that is not there. What the system says of each is its own words with the name of the program put
//! where the system leaves the place of its name (`why_not_run`), never `%1` and never the number of the error.
//!
//! The site of a Thread that wakes (`Out::Wake`) and the one that begins the agent again after a sign-in are in the loop of `cursio acp` itself, which reads the keys and the
//! screen of the pane it runs in: no test here runs that loop, and both build their words with the same `why_not_run` as the two below.

#[cfg(windows)]
use super::*;
#[cfg(windows)]
use std::sync::Arc;

/// A file that is no program, with the name that a program has.
#[cfg(windows)]
fn no_program(scratch: &crate::testkit::scratch::Scratch) -> String {
    let file = scratch.create().join("agent.exe");
    std::fs::write(&file, "this is text and no program").expect("a file");
    file.to_string_lossy().into_owned()
}

/// What the engine is told when an agent that it asked to be begun again could not be run.
#[cfg(windows)]
fn told_of_the_restart_of(program: &str) -> Ev {
    let command = vec![program.to_string()];
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let accounts = crate::testkit::scratch::fresh("start-words-accounts");
    let cwd = std::env::temp_dir();
    let own = |_: &str| false;
    let start = cli::Start { command: &command, cwd: &cwd, omp_rpc: false, accounts: &accounts, own: &own, direct: true };
    let mut agent = None;
    let told = cli::restart_agent(&mut agent, &start, &tx, &rx, &backlog);
    assert!(agent.is_none(), "nothing was run");
    told
}

#[cfg(windows)]
#[test]
fn an_agent_that_is_begun_again_and_is_no_program_is_told_with_the_name_of_the_file_and_no_template_of_the_system() {
    let scratch = crate::testkit::scratch::Scratch::new("start-words-restart");
    let program = no_program(&scratch);
    let Ev::Restarted(Err(words)) = told_of_the_restart_of(&program) else { panic!("the start of a file of text was told as one that went well") };
    assert!(words.starts_with(&format!("cannot run {program}: ")), "{words}");
    assert!(!words.contains("%1") && !words.contains("os error"), "what the system says of a file that is no program, in no template and no number: {words}");
}

#[cfg(windows)]
#[test]
fn an_agent_that_is_begun_again_and_is_not_on_this_computer_is_told_as_not_there() {
    let program = "cursio-start-words-no-such-program";
    let Ev::Restarted(Err(words)) = told_of_the_restart_of(program) else { panic!("the start of a program that is not here was told as one that went well") };
    assert_eq!(words, format!("cannot run {program}: it is not there"));
}

#[cfg(windows)]
#[test]
fn a_sign_in_that_is_no_program_is_told_with_the_name_of_the_file_and_no_template_of_the_system() {
    let scratch = crate::testkit::scratch::Scratch::new("start-words-login");
    let program = no_program(&scratch);
    let Err(words) = cli::run_login(std::slice::from_ref(&program), None, &std::env::temp_dir(), &[], &[]) else { panic!("a file of text was run") };
    assert!(words.starts_with(&format!("cannot run {program}: ")), "{words}");
    assert!(!words.contains("%1") && !words.contains("os error"), "{words}");
}

#[cfg(windows)]
#[test]
fn a_sign_in_that_is_not_on_this_computer_is_told_as_not_there() {
    let program = "cursio-start-words-no-such-program".to_string();
    let Err(words) = cli::run_login(std::slice::from_ref(&program), None, &std::env::temp_dir(), &[], &[]) else { panic!("a program that is not here was run") };
    assert_eq!(words, format!("cannot run {program}: it is not there"));
}
