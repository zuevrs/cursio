//! Tests only: what Cursio says and how long it waits when an agent's OWN program is asked to put Cursio's tools on its list
//! (`cursio mcp install|uninstall`, and the Settings page of tools that calls the same thing from a background thread and keeps its rows
//! busy until it comes back). The programs are stand-ins of the test, `sh` scripts in a folder of the test's own that is the whole PATH,
//! named as the agent's program is looked for; never a real `claude`, `codex` or `pi`.

#[cfg(unix)]
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::sync::mpsc;
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
use super::states::*;
#[cfg(unix)]
use crate::mcp_setup::{self, Agent, Line};
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::slack_for;
#[cfg(unix)]
use crate::testkit::stage::executable;

#[cfg(unix)]
fn stand_in(dir: &Path, name: &str, body: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    executable(&dir.join(name), format!("#!/bin/sh\n{body}\n"))
}

/// A stand-in that ends at once whatever it is asked and whatever it is given to read (nothing: its input is `/dev/null`), run once here before the
/// test starts it (fix161 t6, b573). `mcp_setup::run` gives a program five seconds in a test, and a stand-in that was written a moment ago is held
/// back by the system's first look at a program it has not seen, one at a time over the whole Mac: when ten shards of the gate each start their own
/// new script at once, a script waits for seconds in that queue, the five run out before it has started, and the call says `it did not answer in 5s,
/// and was ended` of a program that would have ended in a millisecond (six of these tests did, in one gate). The first run is paid HERE, with a
/// minute of its own (`stage::first_run`), so that what the call is given its five seconds for is the program's work. A stand-in that does not end
/// at once (it waits, it asks again, it never ends) is not run here: it is `stand_in`.
#[cfg(unix)]
fn quick_stand_in(dir: &Path, name: &str, body: &str) -> PathBuf {
    let program = stand_in(dir, name, body);
    crate::testkit::stage::first_run(&program);
    program
}

/// The call, on a thread of its own, and what it said if it said it within `seconds` (stretched by the slack: a bound on a call that is to come
/// back, never on one that is to be kept waiting).
#[cfg(unix)]
fn within<T: Send + 'static>(seconds: u64, call: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tell, hear) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tell.send(call());
    });
    hear.recv_timeout(slack_for(Duration::from_secs(seconds))).ok()
}

#[cfg(unix)]
fn pid_in(file: &Path) -> Option<i32> {
    let deadline = Instant::now() + slack_for(Duration::from_secs(3));
    while Instant::now() < deadline {
        if let Some(pid) = std::fs::read_to_string(file).ok().and_then(|text| text.trim().parse().ok()) {
            return Some(pid);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

#[cfg(unix)]
fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

/// A failure is ONE line of words that fits a line of the window.
#[cfg(unix)]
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

#[cfg(unix)]
#[test]
fn a_program_that_exits_0_and_says_nothing_is_done_and_says_nothing() {
    let scratch = Scratch::new("agent-files-mcp-quiet");
    let dir = scratch.create().to_path_buf();
    let program = quick_stand_in(&dir, "claude", "exit 0");
    assert_eq!(mcp_setup::run(&program, &words(&["mcp", "add"])), Ok(String::new()));
}

#[cfg(unix)]
#[test]
fn a_program_that_fails_with_its_own_words_is_told_in_one_line_and_those_are_its_words() {
    let scratch = Scratch::new("agent-files-mcp-fails");
    let dir = scratch.create().to_path_buf();
    let program = quick_stand_in(&dir, "claude", "echo \"error: unknown option '--scope'\" >&2; echo \"(Did you mean --socpe?)\" >&2; exit 1");
    let said = mcp_setup::run(&program, &words(&["mcp", "add"])).unwrap_err();
    assert!(said.contains("unknown option"), "the program's own words are told: {said}");
    one_line(&said).unwrap_or_else(|fault| panic!("what is told is not ONE line ({fault}): {said:?}"));
}

#[cfg(unix)]
#[test]
fn a_program_that_fails_and_says_nothing_is_told_by_its_exit_code() {
    let scratch = Scratch::new("agent-files-mcp-mute");
    let dir = scratch.create().to_path_buf();
    let program = quick_stand_in(&dir, "claude", "exit 7");
    assert_eq!(mcp_setup::run(&program, &[]), Err("it failed (7)".to_string()));
}

#[cfg(unix)]
#[test]
fn a_program_that_prints_two_megabytes_is_told_in_a_short_line_and_does_not_fill_the_memory() {
    let scratch = Scratch::new("agent-files-mcp-big");
    let dir = scratch.create().to_path_buf();
    let program = quick_stand_in(&dir, "claude", "head -c 2000000 /dev/zero | tr '\\0' 'x' >&2; exit 1");
    let said = within(20, move || mcp_setup::run(&program, &[])).expect("it came back").unwrap_err();
    one_line(&said).unwrap_or_else(|fault| panic!("what is told of two megabytes is not a line of words ({fault})"));
    let program = quick_stand_in(&dir, "codex", "head -c 2000000 /dev/zero | tr '\\0' 'y'; exit 0");
    let said = within(20, move || mcp_setup::run(&program, &[])).expect("it came back").unwrap();
    assert!(said.len() <= 2_000_000, "what a program that succeeds printed is kept at most as it was");
}

#[cfg(unix)]
#[test]
fn a_program_that_never_ends_is_waited_for_a_bounded_time_and_ended_with_what_it_started() {
    let scratch = Scratch::new("agent-files-mcp-forever");
    let dir = scratch.create().to_path_buf();
    let (own, child) = (dir.join("own.pid"), dir.join("child.pid"));
    let body = format!("echo $$ > {own:?}\nsleep 300 &\necho $! > {child:?}\nwait");
    let program = stand_in(&dir, "claude", &body);
    let started = Instant::now();
    let said = within(30, move || mcp_setup::run(&program, &words(&["mcp", "add"])));
    let (own, child) = (pid_in(&own), pid_in(&child));
    let ended = said.is_some();
    // The call has ended the program's group by the time it is back, but a kill is a signal and not yet a death: what the program started
    // is an orphan by then (the system's first process takes it over and reaps it), and a loaded machine does that a few milliseconds
    // late, or a few seconds (the gate's shard once read `own false, child true` at the instant the call came back). So the two are given
    // time to be gone, and the test says which of them is not.
    let (own_stayed, child_stayed) = (own.is_some_and(|pid| !gone_within(pid, GONE_WITHIN)), child.is_some_and(|pid| !gone_within(pid, GONE_WITHIN)));
    // whatever happened, the test does not leave the program of its own behind
    let kill = |pid: Option<i32>| {
        if let Some(pid) = pid {
            // SAFETY: the pid is of the stand-in this test started.
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
    };
    kill(own);
    kill(child);
    assert!(ended, "the call is not bounded: it was still waiting for a program that never ends after {:?}", started.elapsed());
    let said = said.unwrap();
    let why = said.unwrap_err();
    one_line(&why).unwrap_or_else(|fault| panic!("what is told is not a line of words ({fault}): {why:?}"));
    assert!(why.contains("did not") || why.contains("no answer") || why.contains("too long") || why.contains("gave up"), "it says it ended the wait: {why}");
    assert!(!own_stayed && !child_stayed, "the program and what it started were still running {GONE_WITHIN:?} after the call was over (own {own_stayed}, child {child_stayed})");
}

/// How long what the call ended is given to be gone, after the call is back: a death that the kernel and the system's first process finish is
/// milliseconds on a quiet machine. It is a wait that ends the moment both are gone, so a machine that is quick does not pay it.
#[cfg(unix)]
const GONE_WITHIN: Duration = Duration::from_secs(10);

#[cfg(unix)]
fn gone_now(pid: i32) -> bool {
    // SAFETY: signal 0 only asks whether the process is there.
    unsafe { libc::kill(pid, 0) != 0 }
}

/// Whether the process is gone, looked for again until `within` is over: a process that was sent SIGKILL is there until the kernel has taken it
/// down, and a zombie is there until whoever it belongs to has asked for it (`kill` with no signal is no error for either).
#[cfg(unix)]
fn gone_within(pid: i32, within: Duration) -> bool {
    let deadline = Instant::now() + slack_for(within);
    while !gone_now(pid) {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

#[cfg(unix)]
#[test]
fn a_program_that_asks_a_question_on_its_input_gets_no_answer_and_comes_back_in_one_line() {
    let scratch = Scratch::new("agent-files-mcp-asks");
    let dir = scratch.create().to_path_buf();
    let program = quick_stand_in(&dir, "claude", "printf 'Overwrite cursio? [y/N] '\nread answer\n[ \"$answer\" = y ] || { echo 'aborted: no answer' >&2; exit 1; }\nexit 0");
    let said = within(30, move || mcp_setup::run(&program, &[])).expect("the call did not wait for an answer that cannot come");
    assert_eq!(said, Err("aborted: no answer".to_string()));
    // one that asks again until it is answered is not waited for for ever either
    let own = dir.join("asker.pid");
    let body = format!("echo $$ > {own:?}\nfor turn in $(seq 1 40); do printf 'Overwrite cursio? [y/N] '; read answer || sleep 1; [ \"$answer\" = y ] && exit 0; done\nexit 1");
    let program = stand_in(&dir, "pi", &body);
    let started = Instant::now();
    let said = within(30, move || mcp_setup::run(&program, &[]));
    if let Some(pid) = pid_in(&own) {
        // SAFETY: the pid is of the stand-in this test started.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    let said = said.unwrap_or_else(|| panic!("the call is not bounded: a program that asks again and again was waited for {:?}", started.elapsed()));
    let why = said.unwrap_err();
    one_line(&why).unwrap_or_else(|fault| panic!("({fault}): {why:?}"));
}

#[cfg(unix)]
#[test]
fn a_program_that_says_the_server_is_there_already_is_told_in_its_words() {
    let scratch = Scratch::new("agent-files-mcp-there");
    let dir = scratch.create().to_path_buf();
    let program = quick_stand_in(&dir, "claude", "echo 'MCP server cursio already exists in user config' >&2; exit 1");
    assert_eq!(mcp_setup::run(&program, &[]), Err("MCP server cursio already exists in user config".to_string()));
}

#[cfg(unix)]
#[test]
fn a_program_that_is_not_a_program_is_told_in_words_without_an_os_error_number() {
    let scratch = Scratch::new("agent-files-mcp-not-run");
    let dir = scratch.create().to_path_buf();
    let said = mcp_setup::run(&dir.join("absent"), &[]).unwrap_err();
    assert!(said.contains("was not found") && !said.contains("os error"), "{said}");
    let plain = dir.join("plain");
    std::fs::write(&plain, "#!/bin/sh\nexit 0\n").unwrap();
    let said = mcp_setup::run(&plain, &[]).unwrap_err();
    assert!(!said.contains("os error") && !said.contains("PermissionDenied"), "{said}");
    one_line(&said).unwrap();
}

/// What `cursio mcp install claude` says with the stand-in `body` for `claude` in the only PATH folder, in a home of the test's own that holds
/// a `.claude.json` with a secret in it.
#[cfg(unix)]
fn lines_of(test: &str, body: &str, remove: bool) -> Vec<Line> {
    if let Some(folder) = child_folder() {
        let exe = PathBuf::from("/opt/cursio/cursio");
        quick_stand_in(&folder.join("bin"), "claude", &std::fs::read_to_string(folder.join("body")).unwrap());
        let remove = folder.join("remove").exists();
        let lines = mcp_setup::change_one(Agent::Claude, remove, false, false, &[], &exe);
        let said = lines.iter().map(|line| format!("{}{}", if line.bad { "BAD " } else { "" }, line.text)).collect::<Vec<_>>().join("\n");
        std::fs::write(folder.join("said"), said).unwrap();
        return lines;
    }
    let scratch = Scratch::new("agent-files-mcp-lines");
    let folder = scratch.create().to_path_buf();
    let home = folder.join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join(".claude.json"), format!("{{\"apiKey\": \"{SECRET}\", \"mcpServers\": {{}}}}\n")).unwrap();
    std::fs::create_dir_all(folder.join("bin")).unwrap();
    std::fs::write(folder.join("body"), body).unwrap();
    if remove {
        std::fs::write(folder.join("remove"), "").unwrap();
    }
    let path = format!("{}:/usr/bin:/bin", folder.join("bin").display());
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

#[cfg(unix)]
#[test]
fn install_through_the_agents_own_program_says_one_line_and_never_the_persons_settings() {
    if child_folder().is_some() {
        lines_of("", "", false);
        return;
    }
    let test = "agent_files_tests::mcp_stand_in_tests::install_through_the_agents_own_program_says_one_line_and_never_the_persons_settings";
    let ok = lines_of(test, "exit 0", false);
    assert_eq!(ok.len(), 1);
    assert!(!ok[0].bad && ok[0].text.starts_with("Claude Code: Cursio's tools are on its list"), "{ok:?}");
    let failed = lines_of(test, "echo \"claude: cannot write $HOME/.claude.json\" >&2; exit 1", false);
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
#[cfg(unix)]
#[test]
fn a_warning_that_the_agents_program_printed_where_it_came_out_well_is_shown_under_the_result() {
    if child_folder().is_some() {
        lines_of("", "", false);
        return;
    }
    let test = "agent_files_tests::mcp_stand_in_tests::a_warning_that_the_agents_program_printed_where_it_came_out_well_is_shown_under_the_result";
    let warned = lines_of(test, "echo \"warning: MCP servers are turned off by your organization\" >&2; exit 0", false);
    assert_eq!(warned.len(), 2, "{warned:?}");
    assert!(!warned[0].bad && warned[0].text.starts_with("Claude Code: Cursio's tools are on its list"), "{warned:?}");
    assert_eq!((warned[1].bad, warned[1].text.as_str()), (false, "Claude Code: warning: MCP servers are turned off by your organization"), "{warned:?}");
    let said_aloud = lines_of(test, "echo \"Added MCP server cursio\"; echo \"Warning: servers are turned off by your organization\"; exit 0", false);
    assert_eq!(said_aloud.len(), 2, "{said_aloud:?}");
    assert_eq!(said_aloud[1].text, "Claude Code: Warning: servers are turned off by your organization", "{said_aloud:?}");
    let confirmed = lines_of(test, "echo \"Added MCP server cursio\"; exit 0", false);
    assert_eq!(confirmed.len(), 1, "a confirmation is no warning: {confirmed:?}");
}
