//! The tests of the run of a command that need more of a program than a batch file has, for a Windows: a program that is built by the compiler that builds the tests (`PROBE_SOURCE`) starts a copy
//! of itself and says its number (a batch file cannot), and a flood is a file that `type` prints. The tests of the same names run on a Unix with `sh` and `yes` and `head`.

use super::*;
use crate::testkit::stage_windows::{batch, built, flood};

/// The text of the stand-in program. The first word it is given says what it does: `tree FILE` (starts a copy of itself that waits for a minute, with no output, writes its number in
/// the file, and waits for a minute too), `holds FILE` (the same copy with the outputs it was given, the number in the file, a line on its output, and the end), `wait`, and `models`
/// (writes where it runs and its own number in `where.log` beside it, and says two models).
const PROBE_SOURCE: &str = r#"
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = |at: usize| args.get(at).cloned().unwrap_or_default();
    let exe = std::env::current_exe().unwrap();
    match word(0).as_str() {
        "tree" => {
            let child = Command::new(&exe).arg("wait").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
            std::fs::write(word(1), child.id().to_string()).unwrap();
            std::thread::sleep(Duration::from_secs(60));
        }
        "holds" => {
            let child = Command::new(&exe).arg("wait").stdin(Stdio::null()).stdout(Stdio::inherit()).stderr(Stdio::inherit()).spawn().unwrap();
            std::fs::write(word(1), child.id().to_string()).unwrap();
            println!("p/m");
        }
        "wait" => std::thread::sleep(Duration::from_secs(60)),
        "models" => {
            let mut log = std::fs::OpenOptions::new().create(true).append(true).open(exe.with_file_name("where.log")).unwrap();
            writeln!(log, "{}", std::env::current_dir().unwrap().display()).unwrap();
            writeln!(log, "{}", std::process::id()).unwrap();
            println!("anthropic/claude");
            println!("openai/gpt-5");
        }
        _ => std::process::exit(64),
    }
}
"#;

/// The stand-in program, built, in `dir` as `file`.
fn probe_in(dir: &Path, file: &str) -> PathBuf {
    built(dir, file, "models-probe", PROBE_SOURCE).expect("a compiler to build the stand-in with")
}

/// Whether the process with this number is gone, asked for a moment.
fn gone(pid: i32) -> bool {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while Instant::now() < until {
        if !crate::os_process::is_alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// The same as the Unix test of this name less `_on_windows`: the program starts a copy of itself that waits for a minute, says its number in a file and waits too, and is ended at the
/// limit with the copy. The limit is three seconds where a Unix has 600 milliseconds, for a program that a scanner reads before it runs is slow to begin.
#[test]
fn a_command_that_never_ends_is_ended_at_the_limit_with_what_it_started_on_windows() {
    let scratch = Scratch::new("probe-run-never");
    let dir = scratch.create();
    let program = probe_in(dir, "probe.exe");
    let (started, then) = (dir.join("child.pid"), Instant::now());
    let ended = run_command(&program, &["tree", &started.display().to_string()], dir, crate::testkit::slack_for(Duration::from_secs(3)));
    let why = ended.expect_err("it did not answer");
    assert!(why.contains("did not answer"), "{why}");
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "the limit was kept: {:?}", then.elapsed());
    assert!(gone(pid_in(&started)), "what the program started is ended with it");
}

/// The same as the Unix test: more than four mebibytes is stopped and said so, here a file of nine million bytes that a batch file prints.
#[test]
fn a_command_that_prints_without_end_is_stopped_at_four_mebibytes_on_windows() {
    let scratch = Scratch::new("probe-run-flood");
    let dir = scratch.create();
    let program = flood(dir, "flood", b'x', 9_000_000);
    let then = Instant::now();
    let why = run_command(&program, &[], dir, Duration::from_secs(30)).expect_err("more than a list can be");
    assert!(why.contains("more than 4 MiB"), "{why}");
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(20)), "{:?}", then.elapsed());
}

/// The same as the Unix test: the program ends and a copy of it that was given the outputs lives on; the answer is not waited for it, and the copy is ended.
#[test]
fn a_command_that_ends_and_leaves_a_child_with_its_output_is_not_waited_for_on_windows() {
    let scratch = Scratch::new("probe-run-child");
    let dir = scratch.create();
    let program = probe_in(dir, "probe.exe");
    let started = dir.join("child.pid");
    let then = Instant::now();
    assert_eq!(run_command(&program, &["holds", &started.display().to_string()], dir, Duration::from_secs(20)), Ok("p/m\n".to_string()));
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "the child that holds the pipe is ended, not waited for: {:?}", then.elapsed());
    assert!(gone(pid_in(&started)));
}

/// The same as the Unix test: a million short lines are four million bytes, which fit, and make one model. The lines are a file that a batch file prints.
#[test]
fn a_million_short_lines_that_fit_are_read_to_their_end_and_make_one_model_on_windows() {
    let scratch = Scratch::new("probe-run-million");
    let dir = scratch.create();
    let lines = dir.join("lines.txt");
    std::fs::write(&lines, "a/b\n".repeat(1_000_000)).unwrap();
    let program = batch(dir, "million", &format!("type \"{}\"", lines.display()));
    let then = Instant::now();
    let said = run_command(&program, &[], dir, Duration::from_secs(30)).expect("four million bytes fit in what is read");
    assert_eq!(said.lines().count(), 1_000_000);
    assert_eq!(parse(Parse::Slugs, &said), rows(&[("a/b", "a/b")]), "each value once, whatever the number of lines");
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(25)), "{:?}", then.elapsed());
}

/// The same as the Unix test: a read leaves the list in the one file that holds the lists and nothing else of its own; the folder it ran in is taken away and no program of it is left. The
/// program that stands in is the built one, named as the card names the agent, and it says where it ran and its number in a file beside it.
#[test]
fn a_read_leaves_the_list_and_no_other_file_no_folder_and_no_program_on_windows() {
    let scratch = Scratch::new("probe-leaves");
    let dir = scratch.create();
    let (data, programs) = (dir.join("data"), dir.join("programs"));
    std::fs::create_dir_all(&data).unwrap();
    std::fs::create_dir_all(&programs).unwrap();
    probe_in(&programs, "opencode.exe");
    let log = programs.join("where.log");
    let _disk = crate::small_jobs::keep_in(&data);
    let spec = card_of("probe-test-leaves", ModelList::Command { argv: &["models"], parse: Parse::Slugs });
    ask(spec, "Leaves", "", None, vec![programs.clone()]).expect("a job").run();
    assert!(crate::small_jobs::kept_on_disk("probe-test-leaves").is_some(), "the list is kept");
    let mut files: Vec<String> = std::fs::read_dir(&data).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    files.sort();
    assert_eq!(files, ["agent_models_seen.json"], "no other file is written");
    let told = std::fs::read_to_string(&log).unwrap();
    let mut lines = told.lines();
    let folder = lines.next().expect("where it ran");
    assert!(!Path::new(folder).exists(), "the folder the read ran in is taken away: {folder}");
    let pid: i32 = lines.next().expect("its number").trim().parse().unwrap();
    assert!(gone(pid), "no program of the read is left");
}
