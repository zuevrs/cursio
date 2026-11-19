//! A Cursio that a person starts (Explorer, the Start menu, a login item) has the error mode of a program that nobody set up: 0. Where it asks Windows to run a file that Windows will
//! not run (`agent.exe` that holds text, a download that stopped), `CreateProcessW` itself raises "Unsupported 16-Bit Application" and waits for a click, and the Thread that started
//! the agent never says its own words (b2823). `main` begins by asking for the failure as a code (`os_exec::fail_with_a_code_and_no_window`). The program that these tests are is
//! started again with the mode that such a start leaves, does what `main` does first, and then what the start of a Thread does; the other test reads the first line of `main`, which no
//! test runs.

#[cfg(windows)]
use super::*;

/// The variable that makes the test program that is started again do the work of the child, with the file that is no program: without it the child test is a test that does nothing.
#[cfg(windows)]
const CHILD_FILE: &str = "CURSIO_TEST_NO_PROGRAM_FILE";

/// The name of the test that is the child, as the harness says it.
#[cfg(windows)]
const CHILD_TEST: &str = "acp::tests::start_error_mode::a_child_that_begins_as_main_does_starts_a_file_that_is_no_program_and_says_what_it_was_told";

/// What a child says, on a line of its own, of the start that it made.
#[cfg(windows)]
const SAID: &str = "SAID ";

#[cfg(windows)]
#[test]
fn a_child_that_begins_as_main_does_starts_a_file_that_is_no_program_and_says_what_it_was_told() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetErrorMode(mode: u32) -> u32;
    }
    let Some(file) = std::env::var_os(CHILD_FILE) else { return };
    // The mode of a program that Explorer, the Start menu or a login item started: nobody set anything up (the harness of a shell has the mode of the shell, which is why it is set here).
    // SAFETY: `SetErrorMode` takes a set of flags by value and keeps no pointer.
    unsafe { SetErrorMode(0) };
    crate::os_exec::fail_with_a_code_and_no_window();
    let program = file.to_string_lossy().into_owned();
    let (tx, _rx) = mpsc::channel::<Ev>();
    let backlog = std::sync::Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let said = match cli::start_agent(std::slice::from_ref(&program), &std::env::temp_dir(), &tx, &backlog) {
        Ok(_) => "the file that is no program was run".to_string(),
        Err(error) => {
            let options = Options { command: vec![program.clone()], name: Some("Agent".into()), ..chatty() };
            cli::spawn_failure_events(&options, &program, &error).1
        }
    };
    // On a line of its own: the harness has printed the name of the test, without a line end, before it runs.
    println!("\n{SAID}{said}");
}

#[cfg(windows)]
#[test]
fn a_file_that_is_no_program_ends_the_start_in_words_of_cursio_and_not_in_a_window_of_the_system_for_a_program_that_began_as_main_does() {
    let scratch = crate::testkit::scratch::Scratch::new("start-error-mode");
    let file = scratch.create().join("agent.exe");
    std::fs::write(&file, "this is text and no program").expect("a file");
    let mut child = crate::os_exec::command(std::env::current_exe().expect("the test program"))
        .args(["--exact", CHILD_TEST, "--nocapture", "--test-threads=1"])
        .env(CHILD_FILE, &file)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("the test program to start itself");
    let bound = crate::testkit::slack_for(Duration::from_secs(20));
    let began = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("the child to be asked") {
            break status;
        }
        if began.elapsed() >= bound {
            // A window of the system that waits for a click belongs to the program that raised it, which ends with it.
            let _ = child.kill();
            let _ = child.wait();
            panic!("the child was still in `CreateProcessW` after {bound:?}: the system's window for a file that is no program held it, and nobody pressed it");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let mut said = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take().expect("the child's output"), &mut said).expect("what the child said");
    assert!(status.success(), "the child ended with {status}: {said}");
    let line = said.lines().find_map(|line| line.strip_prefix(SAID)).unwrap_or_else(|| panic!("the child said nothing of the start: {said}"));
    let program = file.to_string_lossy();
    assert!(line.starts_with(&format!("cursio: acp: cannot run {program}: ")), "the words of Cursio, with the name of the file: {line}");
    assert!(!line.contains("%1"), "a place that the system leaves for the name of the file is no words for a person: {line}");
}

/// `main` is what no test runs, so what it begins with is read from its source: the call is the first thing that it does, before a verb or a pipe or a server is looked at.
#[test]
fn main_asks_for_a_failure_as_a_code_before_it_does_anything_else() {
    let source = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/main.rs")).expect("the source of main");
    let body = source.split("\nfn main() {\n").nth(1).expect("`fn main` is in main.rs");
    let first = body.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with("//")).expect("main does something");
    assert_eq!(first, "os_exec::fail_with_a_code_and_no_window();");
}
