//! The version of an agent read AGAIN, after an update that the window followed (`agents::read_again`, build139). The programs are stand-ins that the
//! test stages itself under the names of the cards (`testkit::stage`; on Windows `testkit::stage_windows`): one that says the version that a file of the test's own holds, so that the test can
//! change what the agent says between two reads, as an update does. No real agent runs, nothing is asked of a network, and the places that agents are
//! searched in are given.

use super::agents::*;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(windows)]
use crate::testkit::stage_windows;
use crate::vendors::VendorId;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A folder of this test's own: `bin` is where its agents are.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-read-again-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    assert!(!dir.to_string_lossy().contains('\''), "the scripts below quote the folder in single quotes");
    dir
}

/// An agent in `bin` that writes down what it was asked (`asked`, a line for each start that has words) and then runs `body`. The first run of a
/// program is held back by the system's look at it, which is more than the patience of a read: it is made here, with no words, and a start with no
/// words notes nothing and ends at once (`body` is for the starts that have some).
#[cfg(unix)]
fn agent(dir: &Path, name: &str, body: &str) {
    let here = dir.display();
    let program = stage::executable(
        &dir.join("bin").join(name),
        format!("#!/bin/sh\n[ -n \"$*\" ] || exit 0\nprintf '%s\\n' \"$*\" >> '{here}/asked'\n{body}\n"),
    );
    stage::first_run(&program);
}

/// An agent that says what the file `version` of the folder holds when it is asked for `--version`: the file is what an update changes.
#[cfg(unix)]
fn updatable(dir: &Path, name: &str, now: &str) {
    std::fs::write(dir.join("version"), now).unwrap();
    agent(dir, name, &format!("if [ \"$1\" = \"--version\" ]; then cat '{}/version'; fi", dir.display()));
}

/// `agent` for Windows: a batch file in `bin` (`name.cmd`) that does the same with `body`, a batch snippet, and is run once with no words.
#[cfg(windows)]
fn agent(dir: &Path, name: &str, body: &str) {
    let here = dir.display();
    let program = stage_windows::batch(&dir.join("bin"), name, &format!("if \"%~1\"==\"\" exit /b 0\n>>\"{here}\\asked\" echo %*\n{body}"));
    stage_windows::first_run(&program);
}

/// `updatable` for Windows.
#[cfg(windows)]
fn updatable(dir: &Path, name: &str, now: &str) {
    std::fs::write(dir.join("version"), now).unwrap();
    agent(dir, name, &format!("if \"%~1\"==\"--version\" type \"{}\\version\"", dir.display()));
}

fn places(dir: &Path) -> Vec<PathBuf> {
    vec![dir.join("bin")]
}

fn asked(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("asked")).map_or_else(|_| Vec::new(), |text| text.lines().map(str::to_string).collect())
}

/// The time that a test gives a stand-in to answer: it ends a program that was started and never ends, as the other waits of a test do, and is not a bound on how fast
/// the program is. The patience of `read_again` (`VERSION_WITHIN`, 5 s) is the window's own, what a person waits; a gate that runs a hundred tests that start programs at
/// once on a loaded Mac starts a script later than that now and then (the system looks at each program that it starts, one at a time over the whole Mac), and the read
/// then said `NO_ANSWER` to a test that was about what a read SAYS (b1481). What a read does when the program is too slow is pinned by
/// `a_program_that_does_not_answer_in_time_is_ended_and_says_so`, with a patience of its own.
const LOADED_GATE: Duration = Duration::from_secs(120);

/// The read that `read_again` makes of the agent's version in `dir`, given `LOADED_GATE` for the answer. The start is retried by the read itself until that time
/// (`catalogue::spawn_until`: a start that the system refuses for a moment is made again), so a program that is staged whole and run once is never given up on early.
fn read(vendor: VendorId, dir: &Path) -> Result<String, String> {
    read_within(vendor, &places(dir), LOADED_GATE)
}

#[test]
fn the_version_that_the_program_says_now_is_read_and_a_change_between_two_reads_is_seen() {
    let dir = folder("changes");
    updatable(&dir, "claude", "2.1.2 (Claude Code)\n");
    assert_eq!(read(VendorId::Claude, &dir), Ok("2.1.2".to_string()), "the first read: what the stand-in says before the update");
    // An update changed what the program says.
    std::fs::write(dir.join("version"), "2.1.9 (Claude Code)\n").unwrap();
    assert_eq!(read(VendorId::Claude, &dir), Ok("2.1.9".to_string()), "the second read: what the same stand-in says after the update");
    // Asked what the card says and nothing else, once each time.
    assert_eq!(asked(&dir), ["--version", "--version"]);
}

#[cfg(unix)]
#[test]
fn the_version_is_read_of_the_program_that_was_asked_for_and_not_of_the_first_copy_of_the_places() {
    // Two copies of one agent: the one that the window launches stands in the second place, and a copy that a line put ahead of it stands in the first. The read after an update is of the program
    // that the window launches, whatever stands ahead of it now.
    let dir = folder("same-program");
    let (ahead, launched) = (dir.join("ahead"), dir.join("bin"));
    std::fs::create_dir_all(&ahead).unwrap();
    updatable(&dir, "claude", "2.1.2 (Claude Code)\n");
    let other = stage::executable(&ahead.join("claude"), "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo '9.9.9 (Claude Code)'; fi\n".to_string());
    stage::first_run(&other);
    let (places, program) = (vec![ahead, launched.clone()], launched.join("claude"));
    assert_eq!(read_at_within(VendorId::Claude, &program, &places, LOADED_GATE), Ok("2.1.2".to_string()), "the program that was given says what it says");
    assert_eq!(read_within(VendorId::Claude, &places, LOADED_GATE), Ok("9.9.9".to_string()), "the first copy of the places is another program, and says what it says");
    // A program that is gone from its place (an update moved it) is looked for in the places again.
    std::fs::remove_file(&program).unwrap();
    assert_eq!(read_at_within(VendorId::Claude, &program, &places, LOADED_GATE), Ok("9.9.9".to_string()));
}

#[test]
fn it_reads_the_line_of_each_agent_as_the_first_look_does() {
    let dir = folder("lines");
    for (vendor, name, line, version) in [
        (VendorId::Codex, "codex", "codex-cli 0.164.0", "0.164.0"),
        (VendorId::Omp, "omp", "omp 1.4.2", "1.4.2"),
        (VendorId::Pi, "pi", "v1.2.3", "1.2.3"),
        (VendorId::OpenCode, "opencode", "1.2.3", "1.2.3"),
        (VendorId::Gemini, "gemini", "0.63.1", "0.63.1"),
    ] {
        updatable(&dir, name, &format!("{line}\n"));
        assert_eq!(read(vendor, &dir), Ok(version.to_string()), "{name}: {line}");
    }
}

#[test]
fn a_program_that_is_not_there_says_so_in_the_systems_words() {
    let dir = folder("absent");
    assert_eq!(read_again(VendorId::Claude, &places(&dir)), Err("it is not there".to_string()));
    // A folder that has the program under another name, and one that is not a place at all.
    updatable(&dir, "codex", "0.1.0\n");
    assert_eq!(read_again(VendorId::Claude, &places(&dir)), Err("it is not there".to_string()));
    assert_eq!(read_again(VendorId::Claude, &[]), Err("it is not there".to_string()));
    assert_eq!(read_again(VendorId::Claude, &[PathBuf::from("relative/bin")]), Err("it is not there".to_string()), "a relative place is no place");
}

#[test]
fn a_program_that_ends_with_an_error_or_says_no_version_has_its_own_words() {
    let dir = folder("fails");
    #[cfg(unix)]
    agent(&dir, "claude", "exit 3");
    #[cfg(windows)]
    agent(&dir, "claude", "exit /b 3");
    assert_eq!(read(VendorId::Claude, &dir), Err(FAILED.to_string()));
    for (said, why) in [("", NO_VERSION), ("hello", NO_VERSION), ("build 9", NO_VERSION), ("\u{1b}[31m\u{1b}[0m", NO_VERSION)] {
        #[cfg(unix)]
        agent(&dir, "claude", &format!("printf '%s\\n' '{said}'"));
        #[cfg(windows)]
        agent(&dir, "claude", &format!("echo.{said}"));
        assert_eq!(read(VendorId::Claude, &dir), Err(why.to_string()), "it said {said:?}");
    }
}

#[test]
fn a_program_that_does_not_answer_in_time_is_ended_and_says_so() {
    let dir = folder("hangs");
    #[cfg(unix)]
    agent(&dir, "claude", "sleep 30");
    // A program that waits half a minute: `ping` to this computer, once a second.
    #[cfg(windows)]
    agent(&dir, "claude", "ping -n 31 127.0.0.1 >nul");
    let began = std::time::Instant::now();
    assert_eq!(read_within(VendorId::Claude, &places(&dir), Duration::from_millis(300)), Err(NO_ANSWER.to_string()));
    // Under the stand-in's `sleep 30`, which is what tells a program that was let go of from one that was waited for.
    assert!(
        began.elapsed() < crate::testkit::slack_below(Duration::from_secs(20), Duration::from_secs(30)),
        "the program was let go of at the time it was given, not waited for"
    );
}

#[test]
fn a_version_that_the_program_says_on_its_other_output_is_read_too() {
    let dir = folder("stderr");
    #[cfg(unix)]
    agent(&dir, "claude", "echo '2.1.9 (Claude Code)' >&2");
    #[cfg(windows)]
    agent(&dir, "claude", ">&2 echo 2.1.9 (Claude Code)");
    assert_eq!(read(VendorId::Claude, &dir), Ok("2.1.9".to_string()));
}

#[test]
fn a_card_with_no_way_to_ask_starts_nothing() {
    let dir = folder("no-way");
    // Mended to a deliberate change (2026-11-19): the card that says none was Grok's, which now says `version`; no card of the nine says none any more, and the one that does
    // is the card that exists in a test build only (`vendors/tenth.rs`), which is what stands here.
    updatable(&dir, "tenth-agent", "0.1.0\n");
    assert_eq!(VendorId::Tenth.spec().version_args, None, "this test is about the card that says none");
    assert_eq!(read_again(VendorId::Tenth, &places(&dir)), Err(NO_WAY.to_string()));
    assert!(asked(&dir).is_empty(), "a program of an agent whose way is not known is not started");
}

#[test]
fn the_words_that_say_why_are_plain_and_go_after_a_colon() {
    for why in [NO_WAY, NO_ANSWER, FAILED, NO_VERSION] {
        assert!(why.chars().next().is_some_and(char::is_lowercase) && !why.ends_with('.') && !why.contains('!'), "{why}");
    }
}

#[test]
fn the_first_look_reads_from_the_card_too_and_an_agent_that_is_not_installed_is_not_a_candidate() {
    let dir = folder("candidates");
    // Mended to the new fact (the real look of 2026-11-21): this test kept dsh out as the card with a way to ask and no feed, and dsh has a feed now (its npm package), so it is a
    // candidate where its program is. What is kept out here is an agent whose program is not in a place that is searched.
    for (name, version) in [("claude", "2.1.2"), ("codex", "0.162.0"), ("dsh", "0.1.0")] {
        updatable(&dir, name, &format!("{version}\n"));
    }
    let found: Vec<VendorId> = candidates(&places(&dir)).iter().map(|candidate| candidate.vendor).collect();
    assert_eq!(found, [VendorId::Claude, VendorId::Codex, VendorId::Dsh], "dsh has a feed now: it is looked at, and gemini, which is not here, is not");
    assert!(asked(&dir).is_empty(), "choosing candidates starts nothing");
}

#[cfg(unix)]
#[test]
fn a_script_shim_on_windows_is_given_the_longer_time_to_say_its_version_and_a_plain_program_what_the_read_was_given() {
    let dir = folder("shim");
    // The same slow answer, a second long, from a script that Windows runs through a shell and from a plain program, to a read that is given a third of it.
    let slow = "sleep 1; echo '2.1.9 (Claude Code)'";
    agent(&dir, "agent.cmd", slow);
    agent(&dir, "agent", slow);
    let (shim, plain) = (dir.join("bin").join("agent.cmd"), dir.join("bin").join("agent"));
    let given = Duration::from_millis(300);
    assert_eq!(read_program(&shim, &["--version"], given, true), Ok("2.1.9".to_string()), "a shim on Windows is given the shim's time");
    assert_eq!(read_program(&plain, &["--version"], given, true), Err(NO_ANSWER.to_string()), "a plain program on Windows keeps what the read was given");
    assert_eq!(read_program(&shim, &["--version"], given, false), Err(NO_ANSWER.to_string()), "on a Mac the ending means nothing: the shim keeps it too");
}

/// The same on Windows, with the two programs that the names stand for: a batch file (`agent.cmd`, what npm and an agent's own installer put on a PATH) and a plain program that
/// says the same after the same second.
#[cfg(windows)]
#[test]
fn a_cmd_shim_is_given_the_longer_time_to_say_its_version_and_a_plain_program_what_the_read_was_given_on_windows() {
    let dir = folder("shim");
    let bin = dir.join("bin");
    let shim = stage_windows::batch(&bin, "agent", "ping -n 2 127.0.0.1 >nul\necho 2.1.9 (Claude Code)");
    let plain = stage_windows::built(&bin, "agent.exe", "read-again-slow", SLOW_PLAIN_SOURCE).expect("a compiler to build the stand-in with");
    assert_eq!(shim.extension().and_then(|kind| kind.to_str()), Some("cmd"));
    let given = Duration::from_millis(300);
    assert_eq!(read_program(&shim, &["--version"], given, true), Ok("2.1.9".to_string()), "a shim on Windows is given the shim's time");
    assert_eq!(read_program(&plain, &["--version"], given, true), Err(NO_ANSWER.to_string()), "a plain program on Windows keeps what the read was given");
    assert_eq!(read_program(&shim, &["--version"], given, false), Err(NO_ANSWER.to_string()), "on a Mac the ending means nothing: the shim keeps it too");
}

/// A plain program that says its version after a second.
#[cfg(windows)]
const SLOW_PLAIN_SOURCE: &str = r#"
fn main() {
    std::thread::sleep(std::time::Duration::from_secs(1));
    println!("2.1.9 (Claude Code)");
}
"#;
