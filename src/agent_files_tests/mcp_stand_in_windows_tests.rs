//! Tests only: `mcp_stand_in_tests` for a Windows, where a `sh` script is not a program. What Cursio says and how long it waits when an agent's OWN
//! program is asked to put Cursio's tools on its list (`cursio mcp install|uninstall`, and the Settings page of tools that calls the same thing from a
//! background thread and keeps its rows busy until it comes back). The programs are stand-ins of the test: a batch file in a folder of the test's own,
//! named as the agent's program is looked for (an agent that a package manager puts on a Windows is `claude.cmd`), and a copy of a program of the
//! system under the agent's name, which is the way that an agent of the native kind (`claude.exe`) is there; never a real `claude`, `codex` or `pi`.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::states::*;
use crate::mcp_setup::{self, Agent, Line};
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;

/// A batch file named as the agent's program is: `name.cmd` in `dir`, run by the interpreter of the system with the lines of `body`.
fn stand_in(dir: &Path, name: &str, body: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let program = dir.join(format!("{name}.cmd"));
    std::fs::write(&program, format!("@echo off\r\n{}\r\n", body.replace('\n', "\r\n"))).unwrap();
    program
}

/// A stand-in that ends at once whatever it is asked and whatever it is given to read (nothing: its input is the empty device), run once here before the
/// test starts it. `mcp_setup::run` gives a program five seconds in a test, and a file that was written a moment ago is held back by the system's first look
/// at it (the program that looks at what is written, one file at a time over the whole machine), so that on a machine that is busy the five run out before the
/// batch file has started and the call says `it did not answer in 5s, and was ended` of a program that ends in a moment. The first run is paid HERE, with
/// a minute of its own, and the call that follows is made with `run` below, which gives it a minute too: the first run does not pay for the start of every one
/// that follows it (on a busy machine, six calls of this file said `it did not answer in 5s` of a stand-in that had been run once before, b4068). A stand-in
/// that does not end at once (it waits, it asks again, it never ends) is not run here: it is `stand_in`.
fn quick_stand_in(dir: &Path, name: &str, body: &str) -> PathBuf {
    let program = stand_in(dir, name, body);
    first_run(&program);
    program
}

/// How long a test that is not about the wait gives a program to end in: a minute, as the program has outside a test. What such a test judges is what is said of a
/// program that ends in a moment, and a machine that is at its limit starts a batch file later than the five seconds that stand in, in a test, for a program
/// that never ends.
fn patience() -> Duration {
    slack_for(Duration::from_secs(60))
}

/// `mcp_setup::run` for a test that is not about the wait (see `patience`): the calls that this thread makes give the program a minute. It sets that on the
/// thread that calls it, which is the one of a call that a test hands to a thread of its own.
fn run(program: &Path, words: &[String]) -> Result<String, String> {
    let _patient = crate::testkit::mcp_setup::be_patient_for(patience());
    mcp_setup::run(program, words)
}

/// Runs the program once with nothing to read and nothing to say, and waits for it to end or for a minute, whatever it says and however it ends.
fn first_run(program: &Path) {
    let mut command = crate::os_exec::command(program);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let deadline = Instant::now() + slack_for(Duration::from_secs(60));
    let Ok(mut child) = crate::catalogue::spawn_until(&mut command, deadline) else { return };
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(None) => std::thread::sleep(Duration::from_millis(2)),
            _ => return,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// A program of the system, by its name, in the folder of the system's own programs.
fn system_program(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32").join(name)
}

/// The call, on a thread of its own, and what it said if it said it within `seconds` (stretched by the slack: a bound on a call that is to come
/// back, never on one that is to be kept waiting).
fn within<T: Send + 'static>(seconds: u64, call: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tell, hear) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tell.send(call());
    });
    hear.recv_timeout(slack_for(Duration::from_secs(seconds))).ok()
}

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

/// A failure is ONE line of words that fits a line of the window.
fn one_line(why: &str) -> Result<(), String> {
    if why.contains('\n') || why.contains('\r') {
        return Err(format!("more than one line: {} bytes with {} line ends", why.len(), why.matches('\n').count()));
    }
    if why.chars().count() > 300 {
        return Err(format!("{} letters long", why.chars().count()));
    }
    if why.chars().any(|letter| letter.is_control()) {
        return Err("has a control character in it".to_string());
    }
    Ok(())
}

/// Whether a program that runs from the file `image` is there: the system does not let a file that a program runs from be opened for writing, which
/// is how a program that was ended is told from one that was not, with no list of what runs.
fn runs(image: &Path) -> bool {
    match std::fs::OpenOptions::new().write(true).open(image) {
        Ok(_) => false,
        Err(error) => matches!(error.raw_os_error(), Some(5 | 32)),
    }
}

/// How long what the call ended is given to be gone, after the call is back: the end of a program is a request that the system finishes, and a
/// loaded machine finishes it a moment late. It is a wait that ends the moment the program is gone, so a machine that is quick does not pay it.
const GONE_WITHIN: Duration = Duration::from_secs(10);

/// What a call that was to be ended came to.
struct Ended {
    /// A program of `image` was seen to run while the call waited (and `marker`, which the stand-in makes just before it starts it, was there).
    seen_running: bool,
    /// What the call said, if it said it at all.
    said: Option<Result<String, String>>,
    /// The program of `image` is not there any more, `GONE_WITHIN` after the call is back.
    gone: bool,
}

/// Makes the call on a thread of its own and looks at `image` while it waits, and after. The call has `patience` to end the program in, and is given 30 s more to say so.
fn watch(image: &Path, marker: Option<&Path>, patience: Duration, call: impl FnOnce() -> Result<String, String> + Send + 'static) -> Ended {
    let (tell, hear) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tell.send(call());
    });
    let deadline = Instant::now() + patience + slack_for(Duration::from_secs(30));
    let (mut seen_running, mut said) = (false, None);
    while said.is_none() && Instant::now() < deadline {
        seen_running |= marker.is_none_or(|marker| marker.exists()) && runs(image);
        said = hear.try_recv().ok();
        std::thread::sleep(Duration::from_millis(20));
    }
    let gone_by = Instant::now() + slack_for(GONE_WITHIN);
    let mut gone = !runs(image);
    while !gone && Instant::now() < gone_by {
        std::thread::sleep(Duration::from_millis(20));
        gone = !runs(image);
    }
    Ended { seen_running, said, gone }
}

/// The call that is to be ended, watched as `watch` does: with the five seconds of a test first and, where the program was not seen to run in them, with more (20 s, and
/// then a minute). A machine that is at its limit starts a batch file later than five seconds, and a wait that was over before the program began has shown nothing of what
/// it does with one; a second look with more time is a look at the same thing, and the one that is judged is the first in which the program was seen, or the last.
fn watch_with_more_time_where_the_program_was_not_seen(image: &Path, marker: Option<&Path>, program: &Path, words: &[String]) -> Ended {
    let try_for = |seconds: u64| {
        let patience = slack_for(Duration::from_secs(seconds));
        let (program, words) = (program.to_path_buf(), words.to_vec());
        watch(image, marker, patience, move || {
            let _patient = crate::testkit::mcp_setup::be_patient_for(patience);
            mcp_setup::run(&program, &words)
        })
    };
    let mut ended = try_for(5);
    for seconds in [20, 60] {
        if ended.seen_running {
            break;
        }
        ended = try_for(seconds);
    }
    ended
}

fn said_the_wait_was_ended(why: &str) -> bool {
    why.contains("did not") || why.contains("no answer") || why.contains("too long") || why.contains("gave up")
}

#[test]
fn a_batch_file_that_exits_0_and_says_nothing_is_done_and_says_nothing() {
    let scratch = Scratch::new("agent-files-mcp-win-quiet");
    let dir = scratch.create().to_path_buf();
    let program = quick_stand_in(&dir, "claude", "exit /b 0");
    assert_eq!(run(&program, &words(&["mcp", "add"])), Ok(String::new()));
}

#[test]
fn a_batch_file_that_fails_with_its_own_words_is_told_in_one_line_and_those_are_its_words() {
    let scratch = Scratch::new("agent-files-mcp-win-fails");
    let dir = scratch.create().to_path_buf();
    let program = quick_stand_in(&dir, "claude", ">&2 echo error: unknown option '--scope'\n>&2 echo Did you mean --socpe?\nexit /b 1");
    let said = run(&program, &words(&["mcp", "add"])).unwrap_err();
    assert!(said.contains("unknown option"), "the program's own words are told: {said}");
    one_line(&said).unwrap_or_else(|fault| panic!("what is told is not ONE line ({fault}): {said:?}"));
}

#[test]
fn a_batch_file_that_fails_and_says_nothing_is_told_by_its_exit_code() {
    let scratch = Scratch::new("agent-files-mcp-win-mute");
    let dir = scratch.create().to_path_buf();
    let program = quick_stand_in(&dir, "claude", "exit /b 7");
    assert_eq!(run(&program, &[]), Err("it failed (7)".to_string()));
}

/// A start that is late is what a machine at its limit does to every stand-in of this file, and it was the whole of what the red ones said (`it did not answer in 5s`,
/// b4068). Six seconds before the first word is more than the five that a call has in a test, and a test that is not about the wait is given a minute (`run`).
#[test]
fn a_batch_file_that_begins_six_seconds_late_is_waited_for_by_a_test_that_is_not_about_the_wait() {
    let scratch = Scratch::new("agent-files-mcp-win-late");
    let dir = scratch.create().to_path_buf();
    let program = stand_in(&dir, "claude", "ping -n 7 127.0.0.1 >nul\n>&2 echo error: begun late\nexit /b 1");
    assert_eq!(run(&program, &words(&["mcp", "add"])), Err("error: begun late".to_string()));
}

#[test]
fn a_batch_file_that_prints_two_megabytes_is_told_in_a_short_line_and_does_not_fill_the_memory() {
    let scratch = Scratch::new("agent-files-mcp-win-big");
    let dir = scratch.create().to_path_buf();
    // 20,000 lines of a hundred letters with their line ends: two million bytes, which a batch file can only say by the `type` of a file.
    std::fs::write(dir.join("big.txt"), format!("{}\r\n", "x".repeat(98)).repeat(20_000)).unwrap();
    let program = quick_stand_in(&dir, "claude", "type \"%~dp0big.txt\" 1>&2\nexit /b 1");
    let said = within(20, move || run(&program, &[])).expect("it came back").unwrap_err();
    one_line(&said).unwrap_or_else(|fault| panic!("what is told of two megabytes is not a line of words ({fault})"));
    let program = quick_stand_in(&dir, "codex", "type \"%~dp0big.txt\"\nexit /b 0");
    let said = within(20, move || run(&program, &[])).expect("it came back").unwrap();
    assert!(said.len() <= 2_000_000, "what a program that succeeds printed is kept at most as it was");
}

#[test]
fn a_batch_file_that_never_ends_is_waited_for_a_bounded_time_and_ended_with_what_it_started() {
    let scratch = Scratch::new("agent-files-mcp-win-forever");
    let dir = scratch.create().to_path_buf();
    // The program that the batch file starts is a copy of one of the system's, under a name of its own: the file that it runs from cannot be
    // written while it runs (`runs`), which says whether it is gone.
    let image = dir.join("waits.exe");
    std::fs::copy(system_program("PING.EXE"), &image).unwrap();
    let marker = dir.join("started.txt");
    let program = stand_in(&dir, "claude", "echo started> \"%~dp0started.txt\"\n\"%~dp0waits.exe\" -n 120 127.0.0.1 >nul");
    let started = Instant::now();
    let ended = watch_with_more_time_where_the_program_was_not_seen(&image, Some(&marker), &program, &words(&["mcp", "add"]));
    assert!(ended.seen_running, "the stand-in was never seen to run, with five seconds and then with twenty and then with a minute");
    let said = ended.said.unwrap_or_else(|| panic!("the call is not bounded: it was still waiting for a program that never ends after {:?}", started.elapsed()));
    let why = said.unwrap_err();
    one_line(&why).unwrap_or_else(|fault| panic!("what is told is not a line of words ({fault}): {why:?}"));
    assert!(said_the_wait_was_ended(&why), "it says it ended the wait: {why}");
    assert!(ended.gone, "what the batch file started was still running {GONE_WITHIN:?} after the call was over");
}

#[test]
fn a_program_of_the_native_kind_that_never_ends_is_waited_for_a_bounded_time_and_ended() {
    let scratch = Scratch::new("agent-files-mcp-win-forever-exe");
    let dir = scratch.create().to_path_buf();
    let program = dir.join("claude.exe");
    std::fs::copy(system_program("PING.EXE"), &program).unwrap();
    let started = Instant::now();
    let image = program.clone();
    let ended = watch_with_more_time_where_the_program_was_not_seen(&image, None, &program, &words(&["-n", "120", "127.0.0.1"]));
    assert!(ended.seen_running, "the stand-in was never seen to run, with five seconds and then with twenty and then with a minute");
    let said = ended.said.unwrap_or_else(|| panic!("the call is not bounded: it was still waiting for a program that never ends after {:?}", started.elapsed()));
    let why = said.unwrap_err();
    one_line(&why).unwrap_or_else(|fault| panic!("what is told is not a line of words ({fault}): {why:?}"));
    assert!(said_the_wait_was_ended(&why), "it says it ended the wait: {why}");
    assert!(ended.gone, "the program was still running {GONE_WITHIN:?} after the call was over");
}

#[test]
fn a_batch_file_that_asks_a_question_on_its_input_gets_no_answer_and_comes_back_in_one_line() {
    let scratch = Scratch::new("agent-files-mcp-win-asks");
    let dir = scratch.create().to_path_buf();
    let program = quick_stand_in(&dir, "claude", "set /p answer=Overwrite cursio? [y/N] \nif /i \"%answer%\"==\"y\" exit /b 0\n>&2 echo aborted: no answer\nexit /b 1");
    let said = within(30, move || run(&program, &[])).expect("the call did not wait for an answer that cannot come");
    assert_eq!(said, Err("aborted: no answer".to_string()));
    // one that asks again until it is answered is not waited for for ever either
    let program = stand_in(&dir, "pi", ":again\nset /p answer=Overwrite cursio? [y/N] \nping -n 2 127.0.0.1 >nul\nif /i \"%answer%\"==\"y\" exit /b 0\ngoto again");
    let started = Instant::now();
    let said = within(30, move || mcp_setup::run(&program, &[]));
    let said = said.unwrap_or_else(|| panic!("the call is not bounded: a program that asks again and again was waited for {:?}", started.elapsed()));
    let why = said.unwrap_err();
    one_line(&why).unwrap_or_else(|fault| panic!("({fault}): {why:?}"));
}

#[test]
fn a_batch_file_that_says_the_server_is_there_already_is_told_in_its_words() {
    let scratch = Scratch::new("agent-files-mcp-win-there");
    let dir = scratch.create().to_path_buf();
    let program = quick_stand_in(&dir, "claude", ">&2 echo MCP server cursio already exists in user config\nexit /b 1");
    assert_eq!(run(&program, &[]), Err("MCP server cursio already exists in user config".to_string()));
}

#[test]
fn a_program_that_is_not_there_or_has_no_ending_of_a_program_is_told_in_words_without_an_os_error_number() {
    let scratch = Scratch::new("agent-files-mcp-win-not-run");
    let dir = scratch.create().to_path_buf();
    let said = mcp_setup::run(&dir.join("absent.exe"), &[]).unwrap_err();
    assert!(said.contains("was not found") && !said.contains("os error"), "{said}");
    one_line(&said).unwrap();
    // a file that is text and has no ending that makes it a program: what a package manager leaves beside its batch file for a shell of another kind
    let plain = dir.join("plain");
    std::fs::write(&plain, "#!/bin/sh\nexit 0\n").unwrap();
    let said = mcp_setup::run(&plain, &[]).unwrap_err();
    assert!(!said.contains("os error") && !said.contains("PermissionDenied") && !said.contains('%'), "{said}");
    one_line(&said).unwrap();
}

/// What `cursio mcp install claude` says with the stand-in `body` for `claude` in the only folder of the PATH that is the test's (and the system's
/// own, which a batch file needs), in a home of the test's own that holds a `.claude.json` with a secret in it. `with_shim_of_a_shell` puts beside
/// the batch file the file with no ending that a package manager makes for a shell of another kind.
fn lines_of(test: &str, body: &str, remove: bool, with_shim_of_a_shell: bool) -> Vec<Line> {
    if let Some(folder) = child_folder() {
        let exe = PathBuf::from(r"C:\cursio\cursio.exe");
        quick_stand_in(&folder.join("bin"), "claude", &std::fs::read_to_string(folder.join("body")).unwrap());
        if folder.join("shim").exists() {
            std::fs::write(folder.join("bin").join("claude"), "#!/bin/sh\nexit 0\n").unwrap();
        }
        let remove = folder.join("remove").exists();
        let _patient = crate::testkit::mcp_setup::be_patient_for(patience());
        let lines = mcp_setup::change_one(Agent::Claude, remove, false, false, &[], &exe);
        let said = lines.iter().map(|line| format!("{}{}", if line.bad { "BAD " } else { "" }, line.text)).collect::<Vec<_>>().join("\n");
        std::fs::write(folder.join("said"), said).unwrap();
        return lines;
    }
    let scratch = Scratch::new("agent-files-mcp-win-lines");
    let folder = scratch.create().to_path_buf();
    let home = folder.join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join(".claude.json"), format!("{{\"apiKey\": \"{SECRET}\", \"mcpServers\": {{}}}}\n")).unwrap();
    std::fs::create_dir_all(folder.join("bin")).unwrap();
    std::fs::write(folder.join("body"), body).unwrap();
    for (name, yes) in [("remove", remove), ("shim", with_shim_of_a_shell)] {
        if yes {
            std::fs::write(folder.join(name), "").unwrap();
        }
    }
    let path = format!("{};{}", folder.join("bin").display(), system_program("").display());
    run_child_with(test, &folder, &home, &[("PATH", Path::new(&path)), ("CURSIO_PATH_ONLY", Path::new("1"))]);
    std::fs::read_to_string(folder.join("said"))
        .unwrap_or_default()
        .lines()
        .map(|line| match line.strip_prefix("BAD ") {
            Some(text) => Line::failed(text.to_string()),
            None => Line { text: line.to_string(), bad: false },
        })
        .collect()
}

#[test]
fn install_through_the_agents_own_batch_file_says_one_line_and_never_the_persons_settings() {
    if child_folder().is_some() {
        lines_of("", "", false, false);
        return;
    }
    let test = "agent_files_tests::mcp_stand_in_windows_tests::install_through_the_agents_own_batch_file_says_one_line_and_never_the_persons_settings";
    let ok = lines_of(test, "exit /b 0", false, false);
    assert_eq!(ok.len(), 1);
    assert!(!ok[0].bad && ok[0].text.starts_with("Claude Code: Cursio's tools are on its list"), "{ok:?}");
    let failed = lines_of(test, ">&2 echo claude: cannot write %USERPROFILE%\\.claude.json\nexit /b 1", false, false);
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert!(failed[0].bad && failed[0].text.starts_with("Claude Code: claude: cannot write"), "{failed:?}");
    one_line(&failed[0].text).unwrap();
    for line in ok.iter().chain(&failed) {
        assert!(!line.text.contains(SECRET), "a line of words shows what the person's settings say: {line:?}");
    }
}

/// A program that comes out well and prints a warning (an agent whose organization turned servers off still writes the entry, and says so) has its warning shown under the result, as a
/// quiet line of its own: it is not a failure. What it says on its error stream is one, and so is a line of its other stream that begins with the word. A confirmation that is no warning
/// is not shown again, and a program that says nothing shows nothing new (b3217, b3233).
#[test]
fn a_warning_that_the_agents_batch_file_printed_where_it_came_out_well_is_shown_under_the_result() {
    if child_folder().is_some() {
        lines_of("", "", false, false);
        return;
    }
    let test = "agent_files_tests::mcp_stand_in_windows_tests::a_warning_that_the_agents_batch_file_printed_where_it_came_out_well_is_shown_under_the_result";
    let warned = lines_of(test, ">&2 echo warning: MCP servers are turned off by your organization\nexit /b 0", false, false);
    assert_eq!(warned.len(), 2, "{warned:?}");
    assert!(!warned[0].bad && warned[0].text.starts_with("Claude Code: Cursio's tools are on its list"), "{warned:?}");
    assert_eq!((warned[1].bad, warned[1].text.as_str()), (false, "Claude Code: warning: MCP servers are turned off by your organization"), "{warned:?}");
    let said_aloud = lines_of(test, "echo Added MCP server cursio\necho Warning: servers are turned off by your organization\nexit /b 0", false, false);
    assert_eq!(said_aloud.len(), 2, "{said_aloud:?}");
    assert_eq!(said_aloud[1].text, "Claude Code: Warning: servers are turned off by your organization", "{said_aloud:?}");
    let confirmed = lines_of(test, "echo Added MCP server cursio\nexit /b 0", false, false);
    assert_eq!(confirmed.len(), 1, "a confirmation is no warning: {confirmed:?}");
}

#[test]
fn the_batch_file_of_an_agent_is_run_and_not_the_file_beside_it_that_a_shell_of_another_kind_reads() {
    if child_folder().is_some() {
        lines_of("", "", false, true);
        return;
    }
    let test = "agent_files_tests::mcp_stand_in_windows_tests::the_batch_file_of_an_agent_is_run_and_not_the_file_beside_it_that_a_shell_of_another_kind_reads";
    let ok = lines_of(test, "exit /b 0", false, true);
    assert_eq!(ok.len(), 1);
    assert!(!ok[0].bad && ok[0].text.starts_with("Claude Code: Cursio's tools are on its list"), "{ok:?}");
}

#[test]
fn what_the_command_interpreter_says_of_a_command_that_is_not_there_is_told_in_the_letters_it_was_said_in() {
    let scratch = Scratch::new("agent-files-mcp-win-oem");
    let dir = scratch.create().to_path_buf();
    // The batch file of an agent whose program was taken away from the computer: the command interpreter says that it cannot find it, in the words and the code
    // page of the computer (a Russian one prints in 866), which is not UTF-8 and is told as a row of replacement characters when it is read as if it were.
    let program = quick_stand_in(&dir, "claude", "cursio-no-such-program-here");
    let said = run(&program, &[]).unwrap_err();
    assert!(!said.contains('\u{fffd}'), "a line of replacement characters is no words: {said:?}");
    assert!(said.contains("cursio-no-such-program-here"), "the line says which command it was: {said:?}");
    one_line(&said).unwrap_or_else(|fault| panic!("({fault}): {said:?}"));
}