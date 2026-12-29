//! The probes of the first screen (`run_within`) for a Windows, where a shell script is no program: what stands in for a program that hangs, one that leaves a child on its output and one that
//! reads, is a program that the compiler of the tests builds (`PROGRAM_SOURCE`) and that does what the name of its own file says (`hangs`, `leaves`, `reads`, `leaves-child`). Each test is the twin
//! of the test of the same name, less `_on_windows`, in `tests.rs`, which says the other programs of the probes in the lines of a batch file.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage_windows::built;

/// The text of the stand-in program. Given the word `wait` it waits for half a minute and says nothing, whatever its name is; otherwise its name says what it does: `hangs` waits for half a minute,
/// `leaves` starts a copy of itself that waits, with the outputs it was given, says its number in `leaves.pid` beside it and says `hello`, `reads` says `got-` and what it was told on its first
/// line, and `leaves-child` starts such a copy, says its number in `sleep.pid` and ends.
const PROGRAM_SOURCE: &str = r#"
use std::io::BufRead;
use std::process::{Command, Stdio};
use std::time::Duration;

fn main() {
    let exe = std::env::current_exe().unwrap();
    if std::env::args().nth(1).as_deref() == Some("wait") {
        std::thread::sleep(Duration::from_secs(30));
        return;
    }
    let stem = exe.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default().to_string();
    let waiting_copy = |pid_file: &str| {
        let child = Command::new(&exe).arg("wait").stdin(Stdio::null()).stdout(Stdio::inherit()).stderr(Stdio::inherit()).spawn().unwrap();
        std::fs::write(exe.with_file_name(pid_file), child.id().to_string()).unwrap();
    };
    match stem.as_str() {
        "hangs" => std::thread::sleep(Duration::from_secs(30)),
        "leaves" => {
            waiting_copy("leaves.pid");
            println!("hello");
        }
        "reads" => {
            let mut line = String::new();
            let _ = std::io::stdin().lock().read_line(&mut line);
            println!("got-{}", line.trim_end());
        }
        "leaves-child" => waiting_copy("sleep.pid"),
        _ => std::process::exit(64),
    }
}
"#;

/// The stand-in program, built, in `dir` as `file`: what it does is what the name of the file says.
fn program_in(dir: &Path, file: &str) -> PathBuf {
    built(dir, file, "firstrun-program", PROGRAM_SOURCE).expect("a compiler to build the stand-in with")
}

/// The number that the stand-in wrote in `file`, waited for a moment: a program that a scanner holds back is late.
fn pid_in(file: &Path) -> i32 {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    loop {
        if let Ok(text) = std::fs::read_to_string(file)
            && let Ok(pid) = text.trim().parse()
        {
            return pid;
        }
        assert!(Instant::now() < until, "the stand-in never said the number of what it started");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Whether the process with this number is gone, asked for a moment; one that is not is ended, so that the folder of the test can be taken away.
fn gone(pid: i32) -> bool {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while Instant::now() < until {
        if !crate::os_process::is_alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = crate::os_process::kill_hard(pid);
    false
}

#[test]
fn a_program_that_hangs_is_given_up_on_with_what_it_left_behind_on_windows() {
    let scratch = Scratch::new("firstrun-hang");
    let dir = scratch.create();
    let hangs = program_in(dir, "hangs.exe");
    // One that leaves a child holding its output open is not waited for either, when it is gone; one that says nothing and waits for input is given none.
    let leaves = program_in(dir, "leaves.exe");
    let reads = program_in(dir, "reads.exe");
    // `hangs` is given up on in 300 ms whenever it starts, which is the answer the test wants. The other two are asked for what a probe is given: the time of a first screen, six times as long where a
    // scanner reads a program before it runs (`limit`).
    let started = Instant::now();
    assert_eq!(run_within(&hangs, &[], crate::testkit::slack_for(Duration::from_millis(300))), Ran::TimedOut);
    assert_eq!(run_within(&leaves, &[], limit(VERSION_WITHIN)), Ran::Ended { code: Some(0), first_line: "hello".into() });
    assert_eq!(run_within(&reads, &[], limit(VERSION_WITHIN)), Ran::Ended { code: Some(0), first_line: "got-".into() });
    // The one that leaves a copy that waits for half a minute: not waiting for it is being well under that, and the copy is ended with its group.
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(25), Duration::from_secs(30)), "{:?}", started.elapsed());
    assert!(gone(pid_in(&dir.join("leaves.pid"))), "what the program left behind was ended with it");
}

#[test]
fn a_grandchild_that_outlives_a_firstrun_probe_is_ended_before_reap_on_windows() {
    let scratch = Scratch::new("firstrun-grandchild");
    let dir = scratch.create();
    let script = program_in(dir, "leaves-child.exe");
    let within = limit(VERSION_WITHIN);
    let deadline = Instant::now() + within;
    let ran = loop {
        let ran = run_within(&script, &[], within);
        if ran != Ran::Failed || Instant::now() >= deadline {
            break ran;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(matches!(ran, Ran::Ended { code: Some(0), .. }), "{ran:?}");
    let pid = pid_in(&dir.join("sleep.pid"));
    assert!(gone(pid), "grandchild {pid} outlived run_within");
}
