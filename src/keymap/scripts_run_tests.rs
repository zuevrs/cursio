//! The run of the program of a key (`scripts_run.rs`; k3 of `build184`): that the line is run whole and not through a shell, in the folder and with the
//! names it was given, that what a failed program says is told in one line, and that what a program says never holds it, or the window, up. The programs
//! are stand-ins of the test's own (`testkit::stage`), shell scripts that write down what they were given or say what the test wants them to say.

use super::scripts_run::{Job, Outcome, READ_MOST, first_line, read_bounded, run};
#[cfg(unix)]
use super::scripts_run::run_in;
#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::time::{Duration, Instant};

/// A folder of this test's own: new and empty, and gone when the test ends.
#[cfg(unix)]
fn folder(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("key-run-{name}"))
}

/// A stand-in program with this text.
#[cfg(unix)]
fn program(dir: &Path, name: &str, text: &str) -> String {
    crate::testkit::stage::executable(&dir.join(name), text).to_string_lossy().into_owned()
}

fn job(argv: &[&str]) -> Job {
    Job { argv: argv.iter().map(|word| word.to_string()).collect(), folder: None, env: Vec::new() }
}

// ---- how it ended ----------------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn a_program_that_ends_well_is_fine_and_one_that_fails_is_told_by_its_status_and_the_first_line_it_said() {
    let dir = folder("ends");
    let fine = program(&dir, "fine", "#!/bin/sh\nexit 0\n");
    assert_eq!(run(&job(&[&fine])), Outcome::Fine);
    let fails = program(&dir, "fails", "#!/bin/sh\necho >&2\necho '  no such table: runs  ' >&2\necho second line >&2\nexit 3\n");
    assert_eq!(run(&job(&[&fails])), Outcome::Failed { status: Some(3), said: "no such table: runs".to_string() }, "a blank line is not the first line");
    let silent = program(&dir, "silent", "#!/bin/sh\nexit 4\n");
    assert_eq!(run(&job(&[&silent])), Outcome::Failed { status: Some(4), said: String::new() });
}

#[cfg(unix)]
#[test]
fn a_program_that_a_signal_ended_has_no_status_and_is_told_so() {
    let dir = folder("signal");
    let killed = program(&dir, "killed", "#!/bin/sh\nkill -9 $$\n");
    let outcome = run(&job(&[&killed]));
    assert_eq!(outcome, Outcome::Failed { status: None, said: String::new() });
    assert_eq!(outcome.words("Thing"), Some("Thing was stopped before it ended".to_string()));
}

#[test]
fn a_program_that_is_not_there_is_not_started_and_says_which_one_in_the_words_of_a_person() {
    let missing = "/nonexistent-folder-of-the-test/cursio-key-run";
    let outcome = run(&job(&[missing]));
    assert_eq!(outcome, Outcome::NotStarted(format!("{missing} is not there")));
    assert_eq!(outcome.words("Build"), Some(format!("Build did not start: {missing} is not there")));
}

#[cfg(unix)]
#[test]
fn a_program_that_is_there_and_may_not_be_run_says_why_with_no_number_in_it() {
    let dir = folder("denied");
    let path = crate::testkit::stage::with_mode(&dir.join("plain"), "#!/bin/sh\nexit 0\n", 0o644);
    let Outcome::NotStarted(why) = run(&job(&[&path.to_string_lossy()])) else { panic!("a file that is not a program is not started") };
    assert_eq!(why, "permission was denied");
}

#[test]
fn a_job_with_no_program_and_a_folder_that_is_not_there_are_not_started_and_say_which() {
    assert_eq!(run(&job(&[])), Outcome::NotStarted("the line has no program in it".to_string()));
    let gone = std::env::temp_dir().join("cursio-key-run-a-folder-that-is-not-there");
    let outcome = run(&Job { folder: Some(gone.clone()), ..job(&["anything"]) });
    assert_eq!(outcome, Outcome::NotStarted(format!("its folder {} is not there", gone.display())));
}

#[test]
fn the_outcome_is_told_in_one_quiet_line_with_the_name_of_the_entry_and_a_run_that_went_well_says_nothing() {
    assert_eq!(Outcome::Fine.words("Thing"), None);
    assert_eq!(Outcome::NotStarted("it is not there".into()).words("Thing"), Some("Thing did not start: it is not there".to_string()));
    assert_eq!(Outcome::Failed { status: Some(3), said: "oops".into() }.words("Thing"), Some("Thing ended with status 3: oops".to_string()));
    assert_eq!(Outcome::Failed { status: Some(3), said: String::new() }.words("Thing"), Some("Thing ended with status 3".to_string()));
    assert_eq!(Outcome::Failed { status: None, said: String::new() }.words("Thing"), Some("Thing was stopped before it ended".to_string()));
}

// ---- what it is given ------------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn the_program_runs_in_the_folder_it_was_given_with_the_three_names_and_its_words_whole() {
    let dir = folder("given");
    let seen = dir.join("seen");
    let text = format!("#!/bin/sh\nprintf '%s|%s|%s|%s|%s|%s\\n' \"$PWD\" \"$CURSIO_PANE\" \"$CURSIO_FOLDER\" \"$CURSIO_PROJECT\" \"$#\" \"$2\" > '{}'\n", seen.display());
    let thing = program(&dir, "thing", &text);
    let work = folder("given-work");
    let env = vec![
        ("CURSIO_PANE".to_string(), "7".to_string()),
        ("CURSIO_FOLDER".to_string(), work.to_string_lossy().into_owned()),
        ("CURSIO_PROJECT".to_string(), String::new()),
    ];
    let outcome = run(&Job { argv: vec![thing, "one".into(), "two words".into()], folder: Some(work.clone()), env });
    assert_eq!(outcome, Outcome::Fine);
    let written = std::fs::read_to_string(&seen).expect("the program wrote down what it was given");
    let parts: Vec<&str> = written.trim_end().split('|').collect();
    let [pwd, pane, folder_name, project, count, second] = parts[..] else { panic!("six parts: {written:?}") };
    assert_eq!(crate::os_fs::canonical(pwd).ok(), crate::os_fs::canonical(&work).ok(), "it ran in the folder");
    assert_eq!((pane, folder_name, project), ("7", work.to_string_lossy().as_ref(), ""));
    assert_eq!((count, second), ("2", "two words"), "an argument with a blank in it is one argument: no shell split it");
}

#[cfg(unix)]
#[test]
fn the_program_is_given_no_input_so_that_it_cannot_ask_a_person_and_wait() {
    let dir = folder("input");
    let reads = program(&dir, "reads", "#!/bin/sh\ncat > /dev/null\n");
    let started = Instant::now();
    assert_eq!(run(&job(&[&reads])), Outcome::Fine, "what it reads is at its end at once");
    assert!(started.elapsed() < crate::testkit::slack_for(Duration::from_secs(30)), "and it did not wait for a key");
}

// ---- what it says ----------------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn a_program_that_says_a_great_deal_on_both_outputs_is_not_held_up_and_only_the_start_of_its_error_output_is_kept() {
    let dir = folder("floods");
    // Four million letters on each output with no line end: far more than a pipe holds, so a run that does not read would hang for ever.
    let floods = program(&dir, "floods", "#!/bin/sh\nhead -c 4000000 /dev/zero | tr '\\0' 'x'\nhead -c 4000000 /dev/zero | tr '\\0' 'e' >&2\nexit 5\n");
    let (tell, hear) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tell.send(run(&job(&[&floods])));
    });
    let outcome = hear.recv_timeout(Duration::from_secs(120)).expect("the run ended: nothing held the program up");
    let Outcome::Failed { status: Some(5), said } = outcome else { panic!("it ended with status 5: {outcome:?}") };
    assert_eq!(said, "e".repeat(160), "the first line, cut to the length that is told");
}

#[cfg(unix)]
#[test]
fn a_program_that_leaves_a_child_with_the_pipes_in_its_hands_is_not_waited_for_past_the_grace() {
    let dir = folder("child");
    let leaves = program(&dir, "leaves", "#!/bin/sh\nsleep 6 &\necho started >&2\nexit 0\n");
    let started = Instant::now();
    let outcome = run(&job(&[&leaves]));
    assert_eq!(outcome, Outcome::Fine, "its own status is what is told");
    // The bound stays under the child's `sleep 6`: stretched for a loaded runner, but never up to the sleep that it tells the call from.
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(6)), "the child's sleep of six seconds was not waited for: {:?}", started.elapsed());
}

#[test]
fn what_a_program_says_is_read_to_its_end_and_only_the_first_part_is_kept() {
    let mut long = std::io::Cursor::new(vec![b'x'; READ_MOST * 3 + 5]);
    assert_eq!(read_bounded(&mut long).len(), READ_MOST);
    assert_eq!(std::io::Read::read(&mut long, &mut [0_u8; 8]).unwrap(), 0, "and the rest was read, so the one who writes is never held up");
    assert_eq!(read_bounded(&mut std::io::Cursor::new(b"short".to_vec())), b"short");
    assert!(read_bounded(&mut std::io::Cursor::new(Vec::new())).is_empty());

    // A source that fails half way keeps what it gave.
    struct Fails(bool);
    impl std::io::Read for Fails {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            if std::mem::replace(&mut self.0, true) {
                return Err(std::io::Error::other("the pipe broke"));
            }
            into[..3].copy_from_slice(b"abc");
            Ok(3)
        }
    }
    assert_eq!(read_bounded(&mut Fails(false)), b"abc");
}

#[test]
fn the_first_line_is_the_first_that_has_something_in_it_with_no_control_character_and_is_cut_whole() {
    assert_eq!(first_line(b""), "");
    assert_eq!(first_line(b"\n  \n\t\n"), "");
    assert_eq!(first_line(b"\n\n  oops  \nsecond"), "oops");
    assert_eq!(first_line(b"a\x07b\x1b[31mc"), "ab[31mc", "a control character is dropped, so a program cannot move the line or the window's title");
    assert!(first_line(b"\xff\xfeok").ends_with("ok"), "bytes that are not text do not stop the line");
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let long = format!("{}{family}", "x".repeat(159));
    assert_eq!(first_line(long.as_bytes()), "x".repeat(159), "a cluster that does not fit is not cut in two");
    assert_eq!(first_line("x".repeat(500).as_bytes()).chars().count(), 160);
}

#[cfg(unix)]
#[test]
fn a_bare_name_is_looked_for_in_the_places_it_is_given_and_a_path_from_the_folder_in_that_folder() {
    let dir = folder("looked-for");
    program(&dir, "thing", "#!/bin/sh\nexit 0\n");
    // A bare name is found in the folders given, and nowhere else (the PATH of an app opened from the Dock is bare).
    assert_eq!(run_in(&job(&["thing"]), std::slice::from_ref(&dir)), Outcome::Fine);
    assert_eq!(run_in(&job(&["thing"]), &[]), Outcome::NotStarted("thing is not there".to_string()));
    // A path that does not begin at the root begins at the folder the program runs in.
    let from_folder = Job { folder: Some(dir.clone()), ..job(&["./thing"]) };
    assert_eq!(run_in(&from_folder, &[]), Outcome::Fine);
    let elsewhere = Job { folder: Some(folder("looked-for-elsewhere")), ..job(&["./thing"]) };
    assert_eq!(run_in(&elsewhere, &[]), Outcome::NotStarted("./thing is not there".to_string()));
}
