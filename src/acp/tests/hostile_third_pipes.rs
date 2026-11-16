//! The third pass of the audit `night_wire_hostile_agent` (2026-11-15), the sixth item: the reader of a REAL child's pipes (`cli::each_line`, the output's and
//! the error pipe's drain, `Backlog`) and what the engine pays for a line once it is read. The first two passes read lines out of memory; a pipe gives them
//! in pieces of its own, fills when nobody reads, and ends when the child does, so each cell here starts a shell (a stand-in: none is a real agent) that
//! writes what an agent should not, and hears it as the Thread does.
//!
//! The second half is about what ONE line costs after the pipe has given it: a message of ten megabytes of nothing but parts (`[0,0,0 ...`), which a `Value`
//! holds at sixteen times its text.

use super::hostile::at_work;
use super::hostile_third::need;
use super::*;
use crate::acp::cli::event_of;
use crate::testkit::matrix::Matrix;
use crate::testkit::slack_for;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// ---- a real child

/// What the engine's channel was given by a child, as tallies: the order of the messages and the end, how many lines of error talk and how long they were.
#[cfg(unix)]
#[derive(Debug, Default)]
struct Heard {
    order: Vec<String>,
    notices: usize,
    logs: usize,
    log_bytes: usize,
    noise_bytes: usize,
    waiting_when_slow: usize,
    took: Duration,
    gone: Option<Option<i32>>,
}

#[cfg(unix)]
fn note(heard: &mut Heard, event: Ev) {
    match event {
        Ev::Agent(Message::Notice { method, .. }) => {
            heard.notices += 1;
            if heard.notices <= 2 {
                heard.order.push(format!("notice {method}"));
            }
        }
        Ev::Agent(Message::Response { id, .. }) => heard.order.push(format!("response {id}")),
        Ev::Agent(Message::Request { id, method, .. }) => heard.order.push(format!("request {id} {method}")),
        Ev::Noise(text) => {
            heard.noise_bytes += text.len();
            heard.order.push("noise".into());
        }
        Ev::Log(text) => {
            heard.logs += 1;
            heard.log_bytes += text.len();
        }
        // The look at what runs under the agent (`Procs`) and the like are the engine's own, and no part of what the child said.
        _ => {}
    }
}

/// Starts `script` as the Thread starts its agent (`cli::start_agent_in`, the real readers, the real queue) and takes what it says up as the engine does,
/// after `sleeps` where the engine is slow to begin: the events that waited for it then are counted before they are taken.
#[cfg(unix)]
fn heard_from(script: &str, sleeps: Duration) -> Result<Heard, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let command = vec!["sh".to_string(), "-c".to_string(), script.to_string()];
    let cwd = std::env::temp_dir();
    let accounts = crate::accounts::accounts_dir();
    let start = cli::Start { command: &command, cwd: &cwd, omp_rpc: false, accounts: &accounts, own: &|name| std::env::var_os(name).is_some(), direct: true };
    let agent = cli::start_agent_in(&start, &tx, &backlog).map_err(|error| format!("the stand-in did not start: {error}"))?;
    let began = std::time::Instant::now();
    let within = slack_for(Duration::from_secs(90));
    let mut heard = Heard::default();
    if !sleeps.is_zero() {
        std::thread::sleep(sleeps);
        let waiting: Vec<Ev> = rx.try_iter().collect();
        heard.waiting_when_slow = waiting.len();
        for event in waiting {
            backlog.taken(&event);
            note(&mut heard, event);
        }
    }
    loop {
        match rx.recv_timeout(within) {
            Ok(Ev::Gone(code)) => {
                heard.gone = Some(code);
                break;
            }
            Ok(event) => {
                backlog.taken(&event);
                note(&mut heard, event);
            }
            Err(_) => return Err(format!("the stand-in said no more in {within:?}: {heard:?}")),
        }
    }
    heard.took = began.elapsed();
    // Let go of as the engine lets go of an agent: the input is closed, and what is left of its group is asked to end.
    let cli::Agent { pid, to, .. } = agent;
    drop(to);
    let _ = crate::os_process::terminate_group(pid);
    Ok(heard)
}

#[cfg(unix)]
#[test]
fn a_real_child_that_writes_a_line_of_ten_megabytes_is_heard_and_what_it_says_next_comes_after_it() {
    let script = r#"printf '{"jsonrpc":"2.0","method":"x/pad","params":{"pad":"'; head -c 10485760 /dev/zero | tr '\0' a; printf '"}}\n{"jsonrpc":"2.0","id":9,"result":{}}\n'"#;
    let heard = heard_from(script, Duration::ZERO).expect("the child is heard");
    eprintln!("MEASURE real child | one line of 10 MiB, then an answer | {} ms of wall clock", heard.took.as_millis());
    assert_eq!(heard.order, ["notice x/pad", "response 9"], "{heard:?}");
    assert_eq!(heard.gone, Some(Some(0)), "{heard:?}");
    assert!(heard.took < slack_for(Duration::from_secs(20)), "{:?}", heard.took);
}

#[cfg(unix)]
#[test]
fn a_real_child_that_floods_its_error_pipe_does_not_hold_back_what_it_says_on_its_output() {
    let script = r#"yes 'the provider says: rate limited, retrying in a moment' | head -c 41943040 >&2; printf '{"jsonrpc":"2.0","id":9,"result":{}}\n'"#;
    let heard = heard_from(script, Duration::ZERO).expect("the child is heard");
    eprintln!(
        "MEASURE real child | 40 MiB of error lines, then an answer | {} ms of wall clock, {} lines of talk, {} bytes",
        heard.took.as_millis(),
        heard.logs,
        heard.log_bytes
    );
    assert_eq!(heard.order, ["response 9"], "the answer is the only message: {heard:?}");
    assert_eq!(heard.gone, Some(Some(0)), "{heard:?}");
    assert!(heard.log_bytes > 30 << 20, "the talk is heard, line by line: {heard:?}");
    assert!(heard.took < slack_for(Duration::from_secs(45)), "{:?}", heard.took);
}

#[cfg(unix)]
#[test]
fn a_real_child_that_says_more_than_the_engine_reads_is_held_to_the_queue_and_loses_nothing() {
    // 400,000 messages of 60 bytes: about 24 MB, where the queue holds 16 MiB at about 200 bytes an event. The engine is slow to begin.
    let script = r#"yes '{"jsonrpc":"2.0","method":"n/n","params":{}}' | head -n 400000; printf '{"jsonrpc":"2.0","id":9,"result":{}}\n'"#;
    let heard = heard_from(script, Duration::from_millis(1500)).expect("the child is heard");
    eprintln!(
        "MEASURE real child | 400,000 notices to an engine that sleeps 1.5 s | {} events waited, {} ms of wall clock",
        heard.waiting_when_slow,
        heard.took.as_millis()
    );
    assert_eq!(heard.notices, 400_000, "nothing is lost: {heard:?}");
    assert_eq!(heard.order.last().map(String::as_str), Some("response 9"), "{heard:?}");
    // What waited, at 128 bytes an event and the text of its parts, is what the queue was made to hold, and a line more.
    assert!(heard.waiting_when_slow * 128 < cli::MOST_QUEUED + (1 << 20), "{} events waited for the engine, of 16 MiB", heard.waiting_when_slow);
}

#[cfg(unix)]
#[test]
fn a_real_child_that_shuts_its_output_and_lives_on_is_told_gone_at_the_mute_wait() {
    // Its output is shut and it goes on: the engine is told it is gone when `MUTE_WAIT` (3 s) is over, not when the child ends (7 s).
    let shut = heard_from("exec 1>&-; sleep 7", Duration::ZERO).expect("the shut child is told gone");
    eprintln!("MEASURE real child | output shut, the child lives 7 s | told gone after {} ms", shut.took.as_millis());
    assert!(shut.took < Duration::from_secs(6), "told gone at the mute wait, not when the child ended: {:?}", shut.took);
    assert_eq!(shut.order, Vec::<String>::new(), "{shut:?}");
}

#[cfg(unix)]
#[test]
fn a_real_child_that_leaves_a_child_on_its_pipe_after_a_line_of_ten_megabytes_is_heard_whole_and_gone_within_moments() {
    // The line is whole when the shell's last bytes are in, and it takes longer than the quiet that the readers are given after the end to make a message of it
    // where the machine is busy; the child of the shell that holds the pipe open says nothing, and is not waited for after the line and the answer behind it.
    let script = r#"sleep 30 & printf '{"jsonrpc":"2.0","method":"x/pad","params":{"pad":"'; head -c 10485760 /dev/zero | tr '\0' a; printf '"}}\n{"jsonrpc":"2.0","id":9,"result":{}}\n'"#;
    let heard = heard_from(script, Duration::ZERO).expect("the child is heard");
    eprintln!("MEASURE real child | one line of 10 MiB, an answer, a child on the pipe | {} ms of wall clock", heard.took.as_millis());
    assert_eq!(heard.order, ["notice x/pad", "response 9"], "{heard:?}");
    assert_eq!(heard.gone, Some(Some(0)), "{heard:?}");
    assert!(heard.took < slack_for(Duration::from_secs(20)), "the end of the shell was waited for for {:?}", heard.took);
}

// ---- the end of an agent, after what it said last

/// What `wait_for_last_words` takes for a reader that holds a line for `holds_for` from the agent's end (none: it holds none), and never says that it is done.
fn waited_for(holds_for: Option<Duration>, quiet: Duration, most: Duration) -> Duration {
    let (holding, stop) = (Arc::new(AtomicBool::new(holds_for.is_some())), Arc::new(AtomicBool::new(false)));
    let began = Instant::now();
    let reader = holds_for.map(|holds_for| {
        let (holding, stop) = (holding.clone(), stop.clone());
        std::thread::spawn(move || {
            let until = Instant::now() + holds_for;
            while Instant::now() < until && !stop.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(5));
            }
            holding.store(false, Ordering::Release);
        })
    });
    cli::wait_for_last_words(|| false, || holding.load(Ordering::Acquire), || false, quiet, most);
    let took = began.elapsed();
    stop.store(true, Ordering::Release);
    if let Some(reader) = reader {
        reader.join().expect("the reader ended");
    }
    took
}

#[test]
fn the_end_of_an_agent_waits_for_a_reader_that_holds_a_line_as_long_as_it_holds_it_and_for_the_line_behind_it() {
    // The reader holds its line for six times the quiet that the readers are given after the end, and then lets go of it: the end is told after that, and not
    // at the first quiet, where the line was still being made.
    let (holds, quiet) = (Duration::from_millis(600), Duration::from_millis(100));
    let took = waited_for(Some(holds), quiet, Duration::from_secs(60));
    assert!(took >= holds, "the end was told after {took:?}, with the line still held for {holds:?}");
    assert!(took < holds + slack_for(Duration::from_secs(10)), "the end was told after {took:?}");
}

#[test]
fn the_end_of_an_agent_is_told_after_the_quiet_where_no_reader_holds_a_line() {
    // A pipe that a child of the agent holds open, and nobody says anything on.
    let quiet = Duration::from_millis(150);
    let took = waited_for(None, quiet, Duration::from_secs(60));
    assert!(took >= quiet, "the end was told after {took:?}, before the quiet of {quiet:?}");
    assert!(took < slack_for(Duration::from_secs(10)), "the end was told after {took:?}");
}

#[test]
fn the_end_of_an_agent_is_told_at_the_most_while_a_reader_goes_on_holding_lines() {
    // A child of the agent that says things without end keeps a reader at work for as long as it likes.
    let most = Duration::from_millis(400);
    let took = waited_for(Some(Duration::from_secs(600)), Duration::from_millis(100), most);
    assert!(took >= most, "the end was told after {took:?}, before the most of {most:?}");
    assert!(took < most + slack_for(Duration::from_secs(10)), "the end was told after {took:?}");
}

#[test]
fn the_end_of_an_agent_is_not_waited_for_when_its_readers_are_done_or_the_engine_let_go_of_it() {
    let (quiet, most) = (Duration::from_secs(600), Duration::from_secs(600));
    let began = Instant::now();
    cli::wait_for_last_words(|| true, || true, || false, quiet, most);
    cli::wait_for_last_words(|| false, || true, || true, quiet, most);
    let took = began.elapsed();
    assert!(took < slack_for(Duration::from_secs(5)), "{took:?}");
}

#[test]
fn a_reader_says_that_it_holds_a_line_from_the_moment_the_line_is_whole_until_it_has_passed_it_on() {
    let holding = AtomicBool::new(false);
    let mut seen = Vec::new();
    cli::each_line_holding(std::io::Cursor::new(b"one\ntwo\n".to_vec()), 100, &holding, |line, _| {
        seen.push((line, holding.load(Ordering::Acquire)));
        true
    });
    assert_eq!(seen, [("one".to_string(), true), ("two".to_string(), true)]);
    assert!(!holding.load(Ordering::Acquire), "a reader that has ended holds nothing");
    // One that is told to stop lets go of the line it stopped at.
    cli::each_line_holding(std::io::Cursor::new(b"one\ntwo\n".to_vec()), 100, &holding, |_, _| false);
    assert!(!holding.load(Ordering::Acquire), "a reader that stopped holds nothing");
}

// ---- one line, once the pipe has given it

/// A message whose `junk` is `count` copies of `inner`: a few bytes of text for each part that a `Value` holds.
fn dense(inner: &str, count: usize) -> String {
    let mut line = String::with_capacity(inner.len() * count + count + 200);
    line.push_str(r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"x"},"junk":["#);
    for n in 0..count {
        if n > 0 {
            line.push(',');
        }
        line.push_str(inner);
    }
    line.push_str("]}}}");
    line
}

/// A message whose `junk` is an object of `count` keys.
fn many_keys(count: usize) -> String {
    let mut line = String::with_capacity(count * 12 + 200);
    line.push_str(r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"x"},"junk":{"#);
    for n in 0..count {
        if n > 0 {
            line.push(',');
        }
        line.push_str(&format!("\"k{n}\":0"));
    }
    line.push_str("}}}}");
    line
}

#[test]
fn a_message_of_ten_megabytes_that_is_all_parts_is_read_and_handled_in_a_bounded_memory() {
    let mut matrix = Matrix::new("a message of parts");
    let one_string = format!(
        r#"{{"jsonrpc":"2.0","method":"session/update","params":{{"update":{{"sessionUpdate":"agent_message_chunk","content":{{"type":"text","text":"x"}},"junk":"{}"}}}}}}"#,
        "j".repeat(10 << 20)
    );
    // A message of more parts than `MOST_PARTS` is refused whole (a few bytes held for it, three times its size at most). One that has fewer is read, and a part
    // is a few hundred bytes of the tree that holds it, thirty times the text of a key and its value: so what the most that is read (a quarter of a million keys, and
    // not a million as before b1784) holds, about a hundred megabytes at once, is told and bounded at forty times the line.
    let cells: Vec<(&str, String, u64)> = vec![
        ("one string of 10 MiB (the control)", one_string, 3),
        ("five million zeros", dense("0", 5_000_000), 3),
        ("three million empty objects", dense("{}", 3_000_000), 3),
        ("three million empty arrays", dense("[]", 3_000_000), 3),
        ("two and a half million one-letter strings", dense("\"a\"", 2_500_000), 3),
        ("six hundred thousand keys, past the most that is read", many_keys(600_000), 40),
        ("a quarter of a million keys, the most that is read", many_keys(262_135), 40),
    ];
    for (damage, line, times) in cells {
        let size = line.len() as u64;
        matrix.cell_costing(damage, size, 1, times, move || {
            let mut talk = at_work();
            let event = event_of(line, false);
            need(matches!(event, Ev::Agent(_) | Ev::Noise(_)), || "an event that is none of the reader's".to_string())?;
            talk.ev(event);
            need(talk.exit.is_none(), || format!("the engine ended with {:?}", talk.exit))?;
            super::hostile::ends_turn(&mut talk, 3);
            need(talk.exit.is_none(), || format!("the engine ended with {:?} at the end of the turn", talk.exit))
        });
    }
    matrix.end();
}
