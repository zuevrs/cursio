//! The sites that say `cannot run PROGRAM: WHY` where the agent's program could not be run (b2245), pinned as `start_matrix_process.rs` pins the one that a Thread's first start
//! says: a real Windows process, a file that is no program, and a program that is not there. What the system says of each is its own words with the name of the program put
//! where the system leaves the place of its name (`why_not_run`), never `%1` and never the number of the error.
//!
//! The site of a Thread that wakes (`Out::Wake`) and the one that begins the agent again after a sign-in are in the loop of `cursio acp` itself, which reads the keys and the
//! screen of the pane it runs in: no test here runs that loop. Their words are made by `cli::cannot_run` and `cli::told_of_a_wake_that_failed`, which the last tests of this file
//! call as the loop does, and a reading of the source holds both sites of the loop to them, so that the words cannot be written again in place where no test would see them.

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

/// What the system says of a program that is not there, as every computer says its kind.
fn not_there() -> std::io::Error {
    std::io::Error::from(std::io::ErrorKind::NotFound)
}

#[test]
fn the_words_for_a_program_that_cannot_be_run_are_the_systems_with_the_name_of_the_program_in_its_place() {
    assert_eq!(cli::cannot_run("/opt/fake/agent", &not_there()), "cannot run /opt/fake/agent: it is not there");
    assert_eq!(
        cli::cannot_run("/opt/fake/agent", &std::io::Error::from(std::io::ErrorKind::PermissionDenied)),
        "cannot run /opt/fake/agent: permission was denied"
    );
    // Windows leaves the place of the name in its words (`%1 is not a valid Win32 application`): the name is put there, and no `%1` is left.
    let says = std::io::Error::other("%1 is not a valid Win32 application");
    assert_eq!(cli::cannot_run(r"C:\agents\a b.exe", &says), r"cannot run C:\agents\a b.exe: C:\agents\a b.exe is not a valid Win32 application");
}

#[test]
fn a_thread_that_wakes_to_an_agent_that_cannot_be_run_tells_the_engine_why_and_then_that_the_agent_is_gone() {
    let told = cli::told_of_a_wake_that_failed("/opt/fake/agent", &not_there());
    let shown = format!("{told:?}");
    let [Ev::Noise(words), Ev::Gone(None)] = told else { panic!("the engine is told the reason first and then that the agent is gone: {shown}") };
    assert_eq!(words, "cannot run /opt/fake/agent: it is not there");
}

/// What the system says when it is asked to run `program` and cannot, as the loop is told by `spawn`.
#[cfg(windows)]
fn refused_to_run(program: &str) -> std::io::Error {
    std::process::Command::new(program).spawn().err().expect("this is no program that runs")
}

#[cfg(windows)]
#[test]
fn a_thread_that_wakes_and_a_start_after_a_sign_in_say_a_file_that_is_no_program_with_its_name_and_no_template_of_the_system() {
    let scratch = crate::testkit::scratch::Scratch::new("start-words-loop");
    let program = no_program(&scratch);
    let error = refused_to_run(&program);
    let after_sign_in = cli::cannot_run(&program, &error);
    assert!(after_sign_in.starts_with(&format!("cannot run {program}: ")), "{after_sign_in}");
    assert!(!after_sign_in.contains("%1") && !after_sign_in.contains("os error"), "what the system says of a file that is no program, in no template and no number: {after_sign_in}");
    let [Ev::Noise(on_waking), Ev::Gone(None)] = cli::told_of_a_wake_that_failed(&program, &error) else { panic!("a wake that failed is told as a line and then as gone") };
    assert_eq!(on_waking, after_sign_in, "the same reason in the same words");
    let missing = "cursio-start-words-no-such-program";
    assert_eq!(cli::cannot_run(missing, &refused_to_run(missing)), format!("cannot run {missing}: it is not there"));
}

/// The text of the loop from the line that has `from` to the line that has `to` after it. A mark that has moved is said by name, so that this test is given the new one.
fn between(source: &str, from: &str, to: &str) -> String {
    let begun = source.find(from).unwrap_or_else(|| panic!("`{from}` is not in the source of the loop any more: give this test the mark of the place that it moved to"));
    let rest = &source[begun..];
    let end = rest.find(to).unwrap_or_else(|| panic!("`{to}` does not follow `{from}` in the source of the loop any more: give this test the mark of the place that it moved to"));
    rest[..end].to_string()
}

/// No test runs the loop of `cursio acp`, so what keeps the words of its two places from being written again in place, where nothing would read them, is that the source says them
/// through the functions that the tests above call.
#[test]
fn the_two_places_of_the_loop_that_begin_the_agent_again_say_it_through_the_functions_that_the_tests_call() {
    let source = crate::testkit::sources::rust_files().get("src/acp/cli.rs").expect("the source of the loop of `cursio acp`");
    let wake = between(source, "Out::Wake { session } =>", "Out::Stop(stop) =>");
    assert!(wake.contains("told_of_a_wake_that_failed("), "a Thread that wakes tells the engine through `told_of_a_wake_that_failed`:\n{wake}");
    assert!(!wake.contains("format!(\"cannot run"), "and has no words of its own:\n{wake}");
    let sign_in = between(source, "let mut result = sign_in_here(", "Ev::LoginDone(result)");
    assert!(sign_in.contains("cannot_run("), "the start after a sign-in says it through `cannot_run`:\n{sign_in}");
    assert!(!sign_in.contains("format!(\"cannot run"), "and has no words of its own:\n{sign_in}");
}
