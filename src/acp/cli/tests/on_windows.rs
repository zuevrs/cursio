//! The tests of `acp::cli` that run an agent, or the sign-in of one, as a program, for a Windows. Where a Unix test has `sh -c SCRIPT` stand for the agent, a program that the test
//! builds stands for it here (`AGENT_SOURCE`, which does what the first word it is given says): a batch file cannot shut its own output, say the number of a program it started, read
//! what it is given a line at a time, or print bytes that are no text. What a test says of the engine is what the Unix one says; where a Unix test's own subject is a signal
//! (the one that ignores the request to end, the one that names the signal that ended a program), it stays with the Unix tests and says so over it.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage_windows::{built, first_run};

/// The text of the stand-in agent. The first word it is given says what it does: `exit-with N`, `sleep SECONDS`, `not-text` (a line that is no text on each output, a message, and a line
/// of talk), `child-holds-the-outputs` (a copy of itself that waits for half a minute with both outputs it was given, a line on each, and the end with 3), `shut-output SECONDS CODE`,
/// `yes` (a line of a hundred bytes after another, for ever), `drain` (reads its input to the end and says nothing), `copy-to FILE`, `number-then-sleep FILE SECONDS`,
/// `child-says-its-number` (a copy of itself that waits for half a minute and has no output, whose number it says, and then it waits), `wait-for FILE` (ends when the file is there),
/// `sign-in WORD` (ends well for the word
/// `--terminal-login` and a variable `SIGN_IN_WAY` that is `a b`), `first-is-login WORD`, `in-folder FOLDER`, `names` (the names of its environment, one on a line, and no value),
/// `environment no:NAME has:NAME...` (ends well when none of the first is set and every one of the second is), and `account FILE` (what the account of its environment is, when it
/// begins and at every line it is told).
const AGENT_SOURCE: &str = r#"
use std::io::{BufRead, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::process::{Command, Stdio};
use std::time::Duration;

fn number(text: &str) -> i32 {
    text.parse().unwrap_or(2)
}

fn seconds(text: &str) -> Duration {
    Duration::from_secs_f64(text.parse().unwrap_or(0.0))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = |at: usize| args.get(at).cloned().unwrap_or_default();
    match word(0).as_str() {
        "exit-with" => std::process::exit(number(&word(1))),
        "sleep" => std::thread::sleep(seconds(&word(1))),
        "not-text" => {
            let mut out = std::io::stdout();
            out.write_all(b"\xff\xfe not text\n{\"jsonrpc\":\"2.0\",\"method\":\"session/update\"}\n").unwrap();
            out.flush().unwrap();
            let mut err = std::io::stderr();
            err.write_all(b"\xff oops\nafter it\n").unwrap();
            err.flush().unwrap();
        }
        "child-holds-the-outputs" => {
            let exe = std::env::current_exe().unwrap();
            let _child = Command::new(exe).args(["sleep", "30"]).stdin(Stdio::null()).stdout(Stdio::inherit()).stderr(Stdio::inherit()).spawn().unwrap();
            println!("said it");
            eprintln!("and this");
            std::process::exit(3);
        }
        "shut-output" => {
            let handle = std::io::stdout().as_raw_handle();
            // SAFETY: the handle is the standard output of this process, which says nothing after it is shut here.
            drop(unsafe { std::fs::File::from_raw_handle(handle) });
            std::thread::sleep(seconds(&word(1)));
            std::process::exit(number(&word(2)));
        }
        "yes" => {
            let chunk = format!("{}\n", "x".repeat(99)).repeat(1024);
            let mut out = std::io::stdout().lock();
            while out.write_all(chunk.as_bytes()).is_ok() && out.flush().is_ok() {}
        }
        "drain" => {
            std::io::copy(&mut std::io::stdin(), &mut std::io::sink()).unwrap();
        }
        "copy-to" => {
            let mut file = std::fs::File::create(word(1)).unwrap();
            std::io::copy(&mut std::io::stdin(), &mut file).unwrap();
        }
        "number-then-sleep" => {
            std::fs::write(word(1), std::process::id().to_string()).unwrap();
            std::thread::sleep(seconds(&word(2)));
        }
        "child-says-its-number" => {
            let exe = std::env::current_exe().unwrap();
            let child = Command::new(exe).args(["sleep", "30"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
            println!("{}", child.id());
            std::thread::sleep(Duration::from_secs(30));
        }
        "wait-for" => {
            let file = word(1);
            let until = std::time::Instant::now() + Duration::from_secs(60);
            while !std::path::Path::new(&file).exists() && std::time::Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        "sign-in" => {
            let well = word(1) == "--terminal-login" && std::env::var("SIGN_IN_WAY").is_ok_and(|way| way == "a b");
            std::process::exit(if well { 0 } else { 1 });
        }
        "first-is-login" => std::process::exit(if word(1) == "login" { 0 } else { 1 }),
        "in-folder" => {
            let here = std::fs::canonicalize(std::env::current_dir().unwrap());
            let named = std::fs::canonicalize(word(1));
            std::process::exit(if matches!((here, named), (Ok(a), Ok(b)) if a == b) { 0 } else { 1 });
        }
        "names" => {
            let mut out = std::io::stdout().lock();
            for (name, _) in std::env::vars_os() {
                writeln!(out, "{}", name.to_string_lossy()).unwrap();
            }
        }
        "environment" => {
            let well = args[1..].iter().all(|word| match word.split_once(':') {
                Some(("no", name)) => std::env::var_os(name).is_none(),
                Some(("has", name)) => std::env::var_os(name).is_some(),
                _ => false,
            });
            std::process::exit(if well { 0 } else { 1 });
        }
        "account" => {
            let log = word(1);
            let said = |what: &str| {
                let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&log).unwrap();
                let text = format!("{what} {}\n", std::env::var("CLAUDE_CONFIG_DIR").unwrap_or_default());
                file.write_all(text.as_bytes()).unwrap();
            };
            said("began");
            let mut input = std::io::BufReader::new(std::io::stdin());
            let mut line = Vec::new();
            while input.read_until(b'\n', &mut line).is_ok_and(|count| count > 0) {
                said("told");
                line.clear();
            }
        }
        _ => std::process::exit(64),
    }
}
"#;

/// The stand-in agent, built, in `dir`, and run once before a test begins: a program that was written a moment ago is read by a scanner before it first runs, and that wait is no part of
/// what a test counts (the time that a sign-in is given, how soon an output is shut).
fn agent_in(dir: &Path) -> PathBuf {
    let exe = built(dir, "agent.exe", "acp-cli-agent", AGENT_SOURCE).expect("a compiler to build the stand-in agent with");
    first_run(&exe);
    exe
}

/// The line that starts the stand-in agent `exe` with `modes` after it.
fn line(exe: &Path, modes: &[&str]) -> Vec<String> {
    std::iter::once(exe.display().to_string()).chain(modes.iter().map(|word| word.to_string())).collect()
}

/// Waits until nobody of the group of `pid` is left: a program is not taken off the disk while it runs, and the folder of a test is taken away when the test ends.
fn gone(pid: i32) {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while os_process::is_group_alive(pid) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The same as the Unix test of the name that is this one's less `_on_windows`: the program that is run signs no one in unless it is given what the way adds and the variable that
/// the way sets, and how it ends is the answer. The signal that ended it is named there, and a Windows program has none to be ended by.
#[test]
fn a_sign_in_is_the_agents_program_with_what_the_way_adds_and_how_it_ends_is_the_answer_on_windows() {
    let scratch = Scratch::new("acp-cli-sign-in");
    let exe = agent_in(scratch.create());
    let here = std::env::temp_dir();
    let program = line(&exe, &["sign-in"]);
    let env = vec![("SIGN_IN_WAY".to_string(), "a b".to_string())];
    assert_eq!(run_login(&program, None, &here, &words(&["--terminal-login"]), &env), Ok(()));
    // What the way does not add is not there: the program ends badly, and that is said.
    assert_eq!(run_login(&program, None, &here, &[], &env), Err("it ended with exit code 1".to_string()));
    assert_eq!(run_login(&program, None, &here, &words(&["--terminal-login"]), &[]), Err("it ended with exit code 1".to_string()));
    // An exit code is what it says.
    assert_eq!(run_login(&line(&exe, &["exit-with", "7"]), None, &here, &[], &[]), Err("it ended with exit code 7".to_string()));
}

/// The same as the Unix test: the names that a session of Claude Code leaves in the environment that Cursio was started in are not carried on to the program of an adapter nor to its sign-in, and
/// the folder an agent reads for itself and a person's own provider names stay. The test starts itself again with the names in the environment it gives that one, and the second run
/// looks at what the programs it starts see: the stand-in says the NAMES of its environment, and no value.
#[test]
fn the_program_of_an_adapter_and_its_sign_in_start_without_the_names_of_the_session_that_started_cursio_and_keep_the_persons_own_on_windows() {
    const CHILD: &str = "CURSIO_OUTER_SESSION_TEST_CHILD";
    const THIS: &str = "acp::cli::tests::on_windows::the_program_of_an_adapter_and_its_sign_in_start_without_the_names_of_the_session_that_started_cursio_and_keep_the_persons_own_on_windows";
    const STAYS: [&str; 5] = ["CLAUDE_CONFIG_DIR", "ANTHROPIC_API_KEY", "CODEX_HOME", "CLAUDE_CODE_MADE_UP_BY_THE_TEST", "OPENAI_API_KEY"];
    let outer = crate::vendors::VendorId::Claude.spec().outer_session_env;
    if std::env::var_os(CHILD).is_some() {
        for name in outer.iter().chain(STAYS.iter()) {
            assert!(std::env::var_os(name).is_some(), "the test was not given {name}: what follows would prove nothing");
        }
        let scratch = Scratch::new("acp-cli-outer-session");
        let exe = agent_in(scratch.create());
        // The adapter's program: its environment is its names, one on a line.
        let (tx, rx) = mpsc::channel();
        let agent = start_agent(&line(&exe, &["names"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
        let heard = heard_until_gone(&rx);
        drop(agent);
        let names: Vec<&str> = heard.iter().filter_map(|said| said.strip_prefix("noise: ")).collect();
        for name in outer {
            assert!(!names.contains(name), "the program of the adapter still has {name}");
        }
        for name in STAYS {
            assert!(names.contains(&name), "the program of the adapter lost {name}, which is not a session's");
        }
        // Its sign-in: a program that ends well when none of the names is set and every other one is.
        let mut program = line(&exe, &["environment"]);
        program.extend(outer.iter().map(|name| format!("no:{name}")).chain(STAYS.iter().map(|name| format!("has:{name}"))));
        assert_eq!(run_login(&program, None, &std::env::temp_dir(), &[], &[]), Ok(()), "the sign-in carries a name of the session, or lost one that is not");
        return;
    }
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command.args(["--test-threads", "1", "--exact", THIS]).env(CHILD, "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for name in outer.iter().chain(STAYS.iter()) {
        command.env(name, "a-value-of-the-test");
    }
    let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again");
    let out = child.wait_with_output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && said.contains("1 passed; 0 failed"), "the second run:\n{said}");
}

/// The same as the Unix test, where the bytes that are no text are read as the code page of the computer reads them (a Unix has none, and each is `\u{fffd}`): it is how many
/// letters came of the two bytes that is looked at, and not which.
#[test]
fn an_agent_that_says_what_is_not_text_is_still_heard_and_so_is_what_it_says_after_on_windows() {
    let scratch = Scratch::new("acp-cli-not-text");
    let exe = agent_in(scratch.create());
    let (tx, rx) = mpsc::channel();
    let agent = start_agent(&line(&exe, &["not-text"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
    let heard = heard_until_gone(&rx);
    drop(agent);
    let letters_before = |said: &str, tail: &str| said.strip_suffix(tail).map(|head| head.chars().count());
    assert!(heard.iter().filter_map(|said| said.strip_prefix("noise: ")).any(|said| letters_before(said, " not text") == Some(2)), "{heard:?}");
    assert!(heard.iter().any(|said| said.starts_with("agent: Notice { method: \"session/update\"")), "{heard:?}");
    assert!(heard.iter().filter_map(|said| said.strip_prefix("log: ")).any(|said| letters_before(said, " oops") == Some(1)), "{heard:?}");
    assert!(heard.iter().any(|said| said == "log: after it"), "{heard:?}");
    assert_eq!(heard.last().map(String::as_str), Some("gone: Some(0)"), "{heard:?}");
}

#[test]
fn an_agent_that_ended_is_gone_though_a_child_of_it_still_holds_its_output_open_on_windows() {
    let scratch = Scratch::new("acp-cli-child-holds");
    let exe = agent_in(scratch.create());
    let (tx, rx) = mpsc::channel();
    // The agent says a line on each output and ends; a copy of it, which inherited both, lives on for half a minute.
    let agent = start_agent(&line(&exe, &["child-holds-the-outputs"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
    let began = Instant::now();
    let heard = heard_until_gone(&rx);
    let took = began.elapsed();
    // The group of the agent that was started here is ended, so that the test does not leave the copy running.
    let _ = os_process::kill_hard_group(agent.pid);
    gone(agent.pid);
    assert!(heard.iter().any(|said| said == "noise: said it"), "{heard:?}");
    assert!(heard.iter().any(|said| said == "log: and this"), "{heard:?}");
    assert_eq!(heard.last().map(String::as_str), Some("gone: Some(3)"), "{heard:?}");
    assert!(took < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)), "its end was waited for for {took:?}");
}

#[test]
fn an_agent_that_shut_its_output_and_lives_on_is_told_gone_within_moments_and_not_when_it_ends_on_windows() {
    let scratch = Scratch::new("acp-cli-shut-output");
    let exe = agent_in(scratch.create());
    let (tx, rx) = mpsc::channel();
    // The program shuts its standard output and then waits for half a minute, with its input open: it says nothing and ends in 30 s.
    let agent = start_agent(&line(&exe, &["shut-output", "30", "0"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
    let began = Instant::now();
    let bound = crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30));
    let mut heard = Vec::new();
    while let Ok(ev) = rx.recv_timeout(bound) {
        heard.push(word_of(&ev));
        if matches!(ev, Ev::Gone(_)) {
            break;
        }
    }
    let took = began.elapsed();
    // The group of the agent that was started here is the test's own, and is ended.
    let _ = os_process::kill_hard_group(agent.pid);
    gone(agent.pid);
    assert_eq!(heard.last().map(String::as_str), Some("gone: None"), "no end was told within {bound:?}: {heard:?}");
    assert!(took < bound, "its end was told after {took:?}");
}

#[test]
fn an_agent_that_shut_its_output_and_ended_a_moment_after_is_told_gone_once_on_windows() {
    let scratch = Scratch::new("acp-cli-shut-ended");
    let exe = agent_in(scratch.create());
    let (tx, rx) = mpsc::channel();
    let agent = start_agent(&line(&exe, &["shut-output", "1", "4"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
    // Everything that is told in the time that the stand-in needs and that a late second end would need after it.
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(8));
    let mut ends = Vec::new();
    while let Some(wait) = until.checked_duration_since(Instant::now()) {
        if let Ok(ev) = rx.recv_timeout(wait.min(crate::testkit::slack_for(Duration::from_millis(200))))
            && matches!(ev, Ev::Gone(_))
        {
            ends.push(word_of(&ev));
        }
    }
    let _ = os_process::kill_hard_group(agent.pid);
    gone(agent.pid);
    assert_eq!(ends.len(), 1, "one end: {ends:?}");
    assert!(ends[0] == "gone: Some(4)" || ends[0] == "gone: None", "{ends:?}");
}

#[test]
fn an_agent_that_says_more_than_is_taken_up_is_not_read_further_until_it_is_on_windows() {
    let scratch = Scratch::new("acp-cli-says-more");
    let exe = agent_in(scratch.create());
    let (tx, rx) = mpsc::channel();
    let backlog = Arc::new(Backlog::new(1 << 20));
    // It says a line of a hundred bytes after another, for ever, as fast as they are read.
    let agent = start_agent(&line(&exe, &["yes"]), &std::env::temp_dir(), &tx, &backlog).unwrap();
    // Nothing is taken up: what waits is what the bound lets through, and the reader stops there. The agent is given the time that it needs to say that much (a program that a busy machine
    // began late says it late), and then a quiet moment in which a reader that did not stop would read on.
    let (most, mut waiting) = (1 << 20, 0usize);
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    while Instant::now() < until {
        waiting += rx.try_iter().map(|ev| weight(&ev)).sum::<usize>();
        if backlog.queued() >= most {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(500));
    waiting += rx.try_iter().map(|ev| weight(&ev)).sum::<usize>();
    let held = backlog.queued();
    assert!(held >= most && held < most + 1024, "{held} bytes were let through, for a bound of {most}");
    assert_eq!(held, waiting, "what is counted is what waits");
    // It is read again when what waits is taken up.
    backlog.taken(&Ev::Noise("x".repeat(held)));
    let more = || backlog.queued();
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while Instant::now() < until && more() < most {
        std::thread::sleep(Duration::from_millis(20));
    }
    let said_again = more();
    // The group of the agent that was started here is the test's own, and is ended.
    let _ = os_process::kill_hard_group(agent.pid);
    gone(agent.pid);
    assert!(said_again >= most, "it was not read again after what waited was taken up: {said_again}");
}

#[test]
fn an_agent_that_does_not_read_does_not_hold_up_what_is_said_to_it_on_windows() {
    let scratch = Scratch::new("acp-cli-no-reading");
    let exe = agent_in(scratch.create());
    let (tx, _rx) = mpsc::channel();
    // It never reads: what is said is far more than a pipe holds.
    let agent = start_agent(&line(&exe, &["sleep", "20"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
    let (said, over) = mpsc::channel();
    let to = agent.to.clone();
    std::thread::spawn(move || {
        for _ in 0..100 {
            let _ = to.send("x".repeat(100_000));
        }
        let _ = said.send(());
    });
    let waited = over.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5)));
    let pid = agent.pid;
    agent.retire();
    gone(pid);
    assert!(waited.is_ok(), "saying a line waited for the agent to read it");
}

#[test]
fn an_agent_that_never_reads_is_said_no_more_to_than_the_bound_and_the_saying_does_not_wait_on_windows() {
    let scratch = Scratch::new("acp-cli-bound");
    let exe = agent_in(scratch.create());
    let (tx, _rx) = mpsc::channel();
    // It never reads: what is said is far more than a pipe holds, and than the bound.
    let agent = start_agent(&line(&exe, &["sleep", "20"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
    let line = "x".repeat(100_000);
    let began = Instant::now();
    let (mut taken, mut refused_at) = (0, None);
    for n in 0..400 {
        match agent.to.send(line.clone()) {
            Ok(()) => taken += 1,
            Err(back) => {
                assert_eq!(back, line, "the line is given back as it was said");
                refused_at = Some(n);
                break;
            }
        }
    }
    let took = began.elapsed();
    let waiting = agent.to.waiting();
    let pid = agent.pid;
    agent.retire();
    gone(pid);
    // The pipe holds a little; what the bound lets through is what waits when it is reached, and the line that crossed it.
    let cost = line.len() + PER_LINE;
    assert!(refused_at.is_some(), "400 lines of 100 KB were all taken, which is {} bytes", 400 * cost);
    assert!(waiting >= MOST_WAITING && waiting < MOST_WAITING + cost, "{waiting} bytes wait, for a bound of {MOST_WAITING}");
    assert_eq!(taken * cost, waiting, "what waits is what was taken, as nothing was read");
    assert!(took < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(20)), "saying waited for the agent: {took:?}");
}

#[test]
fn an_agent_that_reads_is_never_refused_however_much_is_said_to_it_over_time_on_windows() {
    let scratch = Scratch::new("acp-cli-reads");
    let exe = agent_in(scratch.create());
    let (tx, _rx) = mpsc::channel();
    let agent = start_agent(&line(&exe, &["drain"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
    let line = "z".repeat(1 << 20);
    // Twice the bound, a line at a time, each once the one before it was written: what was written is no longer counted.
    for n in 0..40 {
        assert_eq!(agent.to.send(line.clone()), Ok(()), "line {n} was refused with {} waiting", agent.to.waiting());
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        while agent.to.waiting() > 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(agent.to.waiting(), 0, "line {n} was not written");
    }
    let pid = agent.pid;
    agent.retire();
    gone(pid);
}

#[test]
fn a_line_said_to_an_agent_whose_input_is_closed_is_given_back_and_not_counted_on_windows() {
    let scratch = Scratch::new("acp-cli-closed-input");
    let exe = agent_in(scratch.create());
    let (tx, rx) = mpsc::channel();
    let agent = start_agent(&line(&exe, &["exit-with", "0"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
    heard_until_gone(&rx);
    // The first line that is said finds the writer thread there, and ends it (the write fails: nobody reads); the next finds
    // nobody.
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    let mut back = None;
    while back.is_none() && Instant::now() < until {
        back = agent.to.send("hello".to_string()).err();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(back.as_deref(), Some("hello"));
    // What is given back is not counted as waiting (nothing is, when nobody is there to write it).
    let before = agent.to.waiting();
    assert_eq!(agent.to.send("again".to_string()), Err("again".to_string()));
    assert_eq!(agent.to.waiting(), before);
    let pid = agent.pid;
    agent.retire();
    gone(pid);
}

#[test]
fn what_is_said_to_an_agent_reaches_it_a_line_at_a_time_in_order_and_ends_with_its_input_on_windows() {
    let scratch = Scratch::new("acp-cli-said");
    let dir = scratch.create().to_path_buf();
    let exe = agent_in(&dir);
    let file = dir.join("said");
    let (tx, _rx) = mpsc::channel();
    let agent = start_agent(&line(&exe, &["copy-to", &file.display().to_string()]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
    for line in ["one", r#"{"two":2}"#, "three"] {
        agent.to.send(line.to_string()).unwrap();
    }
    // Where the saying ends, its input ends: the program is done when what it was given is all there.
    let Agent { to, .. } = agent;
    drop(to);
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    let mut heard = String::new();
    while Instant::now() < until && !heard.ends_with("three\n") {
        std::thread::sleep(Duration::from_millis(20));
        heard = std::fs::read_to_string(&file).unwrap_or_default();
    }
    assert_eq!(heard, "one\n{\"two\":2}\nthree\n");
}

/// What the program of the agent started is ended with it. A Windows has no request that a program can ignore (`terminate_group` ends at once what it cannot ask), so what the
/// Unix test of the same subject says of a child that ignores `SIGTERM` stays there, and here it is the copy that has no output and waits that must be gone.
#[test]
fn what_an_agent_left_running_is_ended_with_it_on_windows() {
    let scratch = Scratch::new("acp-cli-left-running");
    let exe = agent_in(scratch.create());
    let (tx, rx) = mpsc::channel();
    let agent = start_agent(&line(&exe, &["child-says-its-number"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
    let child = loop {
        match rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))) {
            Ok(Ev::Noise(said)) => break said.trim().parse::<i32>().expect("a number"),
            Ok(_) => {}
            Err(_) => panic!("the agent did not say its child"),
        }
    };
    let Agent { pid, to, .. } = agent;
    drop(to);
    end_group(pid, &rx);
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while Instant::now() < until && os_process::is_alive(child) {
        std::thread::sleep(Duration::from_millis(20));
    }
    // The child is not left, whatever the test found.
    let alive = os_process::is_alive(child);
    let _ = os_process::kill_hard(child);
    gone(pid);
    assert!(!alive, "the child of the agent was left running");
}

/// What an agent that is let go of takes with it: the program of the agent is asked to end, and what it started is gone soon after. The part of the Unix test of the same subject that is about
/// a child that ignores the request stays there.
#[test]
fn an_agent_that_is_let_go_of_takes_its_group_with_it_on_windows() {
    let scratch = Scratch::new("acp-cli-let-go");
    let exe = agent_in(scratch.create());
    let (tx, rx) = mpsc::channel();
    let agent = start_agent(&line(&exe, &["child-says-its-number"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
    let child = loop {
        match rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))) {
            Ok(Ev::Noise(said)) => break said.trim().parse::<i32>().expect("a number"),
            Ok(_) => {}
            Err(_) => panic!("the agent did not say its child"),
        }
    };
    let (began, pid) = (Instant::now(), agent.pid);
    agent.retire();
    // `retire` kills what is left two seconds after it asks: the child is gone soon after, and not before.
    let until = began + crate::testkit::slack_for(Duration::from_secs(8));
    while Instant::now() < until && os_process::is_alive(child) {
        std::thread::sleep(Duration::from_millis(20));
    }
    // The child is not left, whatever the test found.
    let alive = os_process::is_alive(child);
    let _ = os_process::kill_hard(child);
    gone(pid);
    assert!(!alive, "the child of the agent was left running after its agent was let go of");
}

#[test]
fn a_sign_in_with_no_sign_of_the_person_is_ended_when_the_time_is_over_and_says_so_on_windows() {
    let scratch = Scratch::new("acp-cli-no-sign");
    let dir = scratch.create().to_path_buf();
    let exe = agent_in(&dir);
    let pid_file = dir.join("pid");
    // The sign-in says its number and waits for a minute; the terminal is never read from.
    let program = line(&exe, &["number-then-sleep", &pid_file.display().to_string(), "60"]);
    let mut ended = false;
    for _round in 1..=3 {
        let _ = std::fs::remove_file(&pid_file);
        let began = Instant::now();
        let result = run_login_within(&program, None, &std::env::temp_dir(), &[], &[], Duration::from_secs(3), &mut || None);
        let took = began.elapsed();
        assert_eq!(result, Err("no sign of the sign-in for 3 seconds; run it again".to_string()));
        assert!(took >= Duration::from_secs(3) && took < crate::testkit::slack_below(Duration::from_secs(30), Duration::from_secs(60)), "it was waited for {took:?}");
        // A program that had not begun in the time it was given (a busy machine, a file that a scanner reads) has said no number: it is run again.
        let Some(pid) = std::fs::read_to_string(&pid_file).ok().and_then(|text| text.trim().parse::<i32>().ok()) else { continue };
        // It is ended, and is not left running with the terminal.
        assert!(!os_process::is_alive(pid), "the sign-in is still running");
        ended = true;
        break;
    }
    assert!(ended, "the sign-in said no number in three runs");
}

#[test]
fn a_way_that_names_its_own_program_runs_that_program_and_not_the_line_the_agent_is_started_with_on_windows() {
    let scratch = Scratch::new("acp-cli-own-program");
    let exe = agent_in(scratch.create());
    let program = exe.display().to_string();
    let here = std::env::temp_dir();
    // The agent is started with a line that signs no one in: `AGENT exit-with 9` ends with 9 whatever is added after it. A way that names a program of its own is that program
    // with its arguments, and none of the line.
    let start = line(&exe, &["exit-with", "9"]);
    let own = words(&["first-is-login", "login"]);
    let ended = |program: Option<&str>, line: &[String], args: &[String]| run_login_within(line, program, &here, args, &[], Duration::from_secs(60), &mut || None);
    assert_eq!(ended(Some(&program), &start, &own), Ok(()), "the program of the way is run with the way's arguments");
    // The same arguments of a way that names no program come after the start line, which is what it was: they are that line's own words, and it ends with 9.
    assert_eq!(ended(None, &start, &own), Err("it ended with exit code 9".to_string()));
    // The program of the way is looked for as any program is and said where it is not there; and it needs no start line to stand after.
    assert_eq!(ended(Some("/nonexistent/opencode"), &start, &[]), Err("cannot run /nonexistent/opencode: it is not there".to_string()));
    assert_eq!(ended(Some(&program), &[], &words(&["exit-with", "0"])), Ok(()));
}

#[test]
fn a_sign_in_that_the_person_is_at_is_not_ended_however_long_it_takes_on_windows() {
    let scratch = Scratch::new("acp-cli-person-at");
    let exe = agent_in(scratch.create());
    // The terminal was read from just now, whenever it is looked at: two seconds are four times the time that there is.
    let result = run_login_within(&line(&exe, &["sleep", "2"]), None, &std::env::temp_dir(), &[], &[], Duration::from_millis(500), &mut || Some(Duration::ZERO));
    assert_eq!(result, Ok(()));
}

/// The part of the Unix test of the same subject that names a signal stays there: a Windows program ends with a code and has none to be ended by.
#[test]
fn the_time_for_a_sign_in_is_counted_from_the_last_sign_of_the_person_and_not_from_the_beginning_on_windows() {
    let scratch = Scratch::new("acp-cli-last-sign");
    let dir = scratch.create().to_path_buf();
    let exe = agent_in(&dir);
    // Without the person it would be ended at 5 seconds. The person is there at 4 seconds, which moves that to 9: the sign-in that is done at 6 is done in time. It is done when the
    // test says so, by a file, at 6 seconds of the test's own clock: how long a program takes to begin (a file that a scanner reads first, a busy machine) is no part of what is counted,
    // and the margins are seconds wide for a machine that stops a program for one.
    let (began, done) = (Instant::now(), dir.join("done"));
    let mut typed = || {
        let elapsed = began.elapsed();
        if elapsed >= Duration::from_secs(6) {
            let _ = std::fs::write(&done, "done");
        }
        elapsed.checked_sub(Duration::from_secs(4))
    };
    let waiting = line(&exe, &["wait-for", &dir.join("done").display().to_string()]);
    let result = run_login_within(&waiting, None, &std::env::temp_dir(), &[], &[], Duration::from_secs(5), &mut typed);
    assert_eq!(result, Ok(()));
    // How a sign-in that ends by itself is told is as it was.
    let ended = run_login_within(&line(&exe, &["exit-with", "3"]), None, &std::env::temp_dir(), &[], &[], Duration::from_secs(60), &mut || None);
    assert_eq!(ended, Err("it ended with exit code 3".to_string()));
}

#[test]
fn the_program_is_run_in_the_folder_of_the_chat_on_windows() {
    let scratch = Scratch::new("acp-cli-folder");
    let exe = agent_in(scratch.create());
    let folder = crate::os_fs::canonical(std::env::temp_dir()).unwrap();
    let program = line(&exe, &["in-folder", &folder.display().to_string()]);
    assert_eq!(run_login(&program, None, &folder, &[], &[]), Ok(()));
    // Another folder is another folder: the root of the disk that this one is on.
    let root = folder.ancestors().last().expect("a root");
    assert_eq!(run_login(&program, None, root, &[], &[]), Err("it ended with exit code 1".to_string()));
}

/// An account is the environment that a process is given when it is STARTED: a switch is seen by the agent that starts after it and never by one that runs. The stand-in is named as
/// the adapter of Claude Code, which is what gives it an account, and it says which one it has when it begins and at every line it is told.
#[test]
fn a_running_agent_keeps_the_account_it_began_with_and_the_one_that_starts_after_a_switch_takes_the_new_one_on_windows() {
    if std::env::var_os("CLAUDE_CONFIG_DIR").is_some() {
        // The variable of the person wins over a profile (`start_agent_mode`): what is looked at here is the profile's.
        return;
    }
    let base = crate::testkit::scratch::fresh("acp-account");
    let store = base.join("accounts");
    let _store = crate::accounts::accounts_dir_for_test(&store);
    let (now, claude) = (1_760_000_000, crate::sessions::Product::Claude);
    crate::accounts::add_in(&store, claude, "alpha", now).unwrap();
    crate::accounts::add_in(&store, claude, "beta", now).unwrap();
    crate::accounts::use_profile_in(&store, claude, "alpha", now).unwrap();
    let (alpha, beta) = (store.join("claude").join("alpha"), store.join("claude").join("beta"));

    let log = base.join("says.log");
    let program = built(&base, "claude-agent-acp.exe", "acp-cli-agent", AGENT_SOURCE).expect("a compiler to build the stand-in agent with");
    // What the program has written, once at least `count` lines of it are there.
    let says = |count: usize| -> Vec<String> {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
        loop {
            let lines: Vec<String> = std::fs::read_to_string(&log).unwrap_or_default().lines().map(str::to_string).collect();
            if lines.len() >= count || Instant::now() > until {
                return lines;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    };

    let (tx, _rx) = mpsc::channel();
    let command = line(&program, &["account", &log.display().to_string()]);
    let first = start_agent(&command, &base, &tx, &roomy()).unwrap();
    assert_eq!(says(1), [format!("began {}", alpha.display())], "the agent that began as the account in use has its folder");
    // The switch: the store says beta now. The agent that runs has been told nothing of it, and is told a line: it is alpha still.
    crate::accounts::use_profile_in(&store, claude, "beta", now).unwrap();
    first.to.send("a line, as a failed turn said again is".to_string()).unwrap();
    assert_eq!(
        says(2),
        [format!("began {}", alpha.display()), format!("told {}", alpha.display())],
        "a process keeps what it was given: saying the turn again to it runs it as the old account"
    );
    // The agent that is started after the switch has the new one.
    let second = start_agent(&command, &base, &tx, &roomy()).unwrap();
    let lines = says(3);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[2], format!("began {}", beta.display()), "{lines:?}");
    // The old one is let go of: its group is gone, which is what lets the new one take its place.
    let gone = |pid: i32| {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        while os_process::is_group_alive(pid) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        !os_process::is_group_alive(pid)
    };
    let (old, new) = (first.pid, second.pid);
    first.retire();
    assert!(gone(old), "the group of the old agent is gone after it was let go of");
    second.retire();
    assert!(gone(new));
}
