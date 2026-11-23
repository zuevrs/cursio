//! The third pass of the audit `night_wire_hostile_agent` (2026-11-15), the second item: the parts of the engine that a single message of an agent does not
//! reach, because what they take is not a message but a FILE the agent writes (its own log), a folder it keeps, a clock that fires twice, an adapter that is held
//! before any Thread has come for it. The first two passes drove the wire; these cells drive what such a part takes IN: a log that has two gigabytes of
//! nothing in it, that is a pipe, that is a line of a quarter of a megabyte, that is written while it is read; an adapter that says a flood before its first
//! answer; the answer of an agent that refuses the door, the failure of a turn, the session that a swap asks for, each part of it of another kind.
//!
//! The cells are `Matrix` cells (a run with `--nocapture` prints the table, and the `MEASURE` lines give the figures); the matrices of messages run one in
//! `STRIDE` of their variants unless `CURSIO_HOSTILE_ALL=1`.

use super::hostile_third::{need, next_goes, ok, own_folder, refused, Window};
use super::own_log::{facts, hole, line_at, now, scratch, write};
use super::tools_door::{dsh, takes_an_address};
use super::*;
use crate::acp::cli::event_of;
use crate::acp::engine::{failure_in_line, failure_since};
#[cfg(unix)]
use crate::acp::engine::tail_of;
use crate::testkit::confuse::{confusions, judged};
use crate::testkit::matrix::Matrix;
use crate::testkit::mutate::thread_cpu_time;
use crate::testkit::slack_for;

const WORDS: &str = "Free usage limit reached. Free models work in OpenCode (https://opencode.ai); subscribe to OpenCode Go to keep going: https://opencode.ai/go";

/// Work that may be held for good by what it was given: it is told to have stopped when it has not come back in `wall`.
/// Only the cells that make a pipe or a link wait with it, and those are for a Unix.
#[cfg(unix)]
fn done_within<T: Send + 'static>(wall: Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (done, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(work());
    });
    heard.recv_timeout(wall).ok()
}

fn cpu_of(work: impl FnOnce()) -> Duration {
    let began = thread_cpu_time();
    work();
    thread_cpu_time().saturating_sub(began)
}

// ---- the agent's own log

/// The line of a failure of session `s1`, as the card reads it.
fn failure_line() -> String {
    line_at(now(), "s1", WORDS)
}

#[test]
fn an_agents_own_log_that_is_huge_or_is_not_a_file_or_is_a_wall_of_one_line_is_read_within_its_bounds() {
    let mut matrix = Matrix::new("own log");
    let since = now() - 5;
    // Two gigabytes of nothing and the failure at the end: the end is read and no more.
    matrix.cell("a log of two gigabytes (a hole) with the failure at its end", 256 << 10, || {
        let folder = scratch("sparse");
        let path = folder.join("opencode.log");
        {
            use std::io::{Seek, SeekFrom, Write};
            let Some(mut file) = hole(&path, 2 << 30) else { return Ok(()) };
            file.seek(SeekFrom::End(0)).unwrap();
            writeln!(file, "\n{}", failure_line()).unwrap();
        }
        let found = failure_since(facts(), std::slice::from_ref(&folder), "s1", since);
        need(found.as_deref() == Some(WORDS), || format!("the failure at the end of a log of two gigabytes was read as {found:?}"))
    });
    // A pipe that is named like a log, beside a log that says the failure: the listing does not take it in.
    #[cfg(unix)]
    matrix.cell("a pipe named opencode-pipe.log beside the log", 1 << 10, || {
        let folder = scratch("pipe");
        let pipe = folder.join("opencode-pipe.log");
        let c = std::ffi::CString::new(pipe.to_string_lossy().as_bytes()).unwrap();
        // SAFETY: a valid, nul-terminated path; mkfifo makes a file and touches nothing else.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        write(&folder, "opencode.log", &format!("{}\n", failure_line()));
        let (folder, since) = (folder.clone(), since);
        let found = done_within(Duration::from_secs(10), move || failure_since(facts(), std::slice::from_ref(&folder), "s1", since));
        need(found.is_some(), || "the engine's look at the agent's log was held by a pipe that is named like one".to_string())?;
        need(found.flatten().as_deref() == Some(WORDS), || "the failure of the log beside the pipe was not read".to_string())
    });
    // The pipe is put in the place of the log between the listing and the open of it: what is opened is a pipe that nobody writes to. The open of a pipe for
    // reading waits for a writer.
    #[cfg(unix)]
    matrix.cell("the file that was listed is a pipe when it is opened", 1 << 10, || {
        let folder = scratch("swap");
        let pipe = folder.join("opencode.log");
        let c = std::ffi::CString::new(pipe.to_string_lossy().as_bytes()).unwrap();
        // SAFETY: a valid, nul-terminated path; mkfifo makes a file and touches nothing else.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        let read = done_within(Duration::from_secs(5), move || tail_of(&pipe));
        need(read.is_some(), || "the read of a log that is a pipe did not come back in 5 s: the engine's thread would be held for good".to_string())?;
        need(read.flatten().is_none(), || "a pipe was read as a log".to_string())
    });
    // A folder named like a log, a link to a file named like a log, and a log that is not there any more.
    matrix.cell("a folder and a link named like a log", 1 << 10, || {
        let folder = scratch("odd");
        std::fs::create_dir(folder.join("opencode-dir.log")).unwrap();
        write(&folder, "target.txt", &format!("{}\n", failure_line()));
        #[cfg(unix)]
        std::os::unix::fs::symlink(folder.join("target.txt"), folder.join("opencode-link.log")).unwrap();
        let found = failure_since(facts(), std::slice::from_ref(&folder), "s1", since);
        need(found.is_none(), || format!("a folder or a link was read as a log: {found:?}"))
    });
    // More files than the listing looks at: the time is the bound's and not the folder's. The cell judges the CPU of the listing alone, below: making the 6,000 files is its
    // setup, and where a scanner looks at every file that is made it costs the thread several times what it costs a quiet machine, which is no cost of the reader.
    matrix.cell_counted("a folder of 6,000 files named like logs", 6_000 * 100, 3, || {
        let folder = scratch("many");
        let began = std::time::SystemTime::now();
        for n in 0..6_000 {
            std::fs::write(folder.join(format!("opencode-{n}.log")), "x\n").unwrap();
        }
        let took = cpu_of(|| {
            let _ = failure_since(facts(), std::slice::from_ref(&folder), "s1", since);
        });
        eprintln!("MEASURE own log | a folder of 6,000 files | {} ms of CPU", took.as_millis());
        need(took < slack_for(Duration::from_secs(2)), || format!("the listing of 6,000 files took {took:?} of CPU"))?;
        // The files that are kept are the NEWEST `MOST_LISTED` by the time they were written, in whatever order a folder lists its names (b3026: NTFS lists them by name, a Unix as it likes), so the
        // failure in the file written last is read wherever its name sorts, here after the 6,000...
        let last = write(&folder, "opencode-z.log", &format!("{}\n", failure_line()));
        let read = failure_since(facts(), std::slice::from_ref(&folder), "s1", since);
        need(read.as_deref() == Some(WORDS), || format!("the failure in the file that was written last of 6,000 was not read: {read:?}"))?;
        // ...and what is left out is what is older than every one that is kept: the same file, made older than the 6,000 by its time, is not looked at, whatever it holds.
        let long_ago = began - Duration::from_secs(2);
        std::fs::File::options().write(true).open(&last).unwrap().set_modified(long_ago).unwrap();
        let left_out = failure_since(facts(), std::slice::from_ref(&folder), "s1", since);
        need(left_out.is_none(), || format!("the failure in a file older than the 6,000 others was read: {left_out:?}"))?;
        // Alone in its folder that file of that age is read: it was left out for the files that are newer than it, and not for its age.
        let alone = scratch("many-old");
        let old = write(&alone, "opencode-z.log", &format!("{}\n", failure_line()));
        std::fs::File::options().write(true).open(&old).unwrap().set_modified(long_ago).unwrap();
        let found = failure_since(facts(), std::slice::from_ref(&alone), "s1", since);
        need(found.as_deref() == Some(WORDS), || format!("the failure in a file of that age, with no other, was not read: {found:?}"))?;
        Ok(())
    });
    // A line of a quarter of a megabyte that is made of what the reader parses: the cost is of the line's size and not of its shape.
    for (name, body) in [
        ("quotes", "\"".repeat(250_000)),
        ("keys with no value", "a=".repeat(120_000)),
        ("the session key again and again", "session.id=s1 ".repeat(18_000)),
        ("the words key again and again", "error.error= ".repeat(19_000)),
        ("backslashes and quotes", "\\\"".repeat(120_000)),
    ] {
        matrix.cell(&format!("a line of {} bytes: {name}", body.len()), body.len() as u64, || {
            let line = format!("timestamp=2026-11-04T05:13:43.396Z level=ERROR message=\"stream error\" providerID=opencode session.id=s1 error.error={body}");
            let took = cpu_of(|| {
                let _ = failure_in_line(facts(), &line, "s1", 0);
            });
            eprintln!("MEASURE own log | a line of {} bytes: {name} | {} ms of CPU", line.len(), took.as_millis());
            need(took < slack_for(Duration::from_secs(2)), || format!("one line of {} bytes took {took:?} of CPU", line.len()))
        });
    }
    // A log that is written while it is read: the file grows and is cut to nothing over and over, and the reader looks at it two hundred times.
    matrix.cell("a log that is rewritten while it is read", 1 << 20, || {
        let folder = scratch("rewritten");
        let path = folder.join("opencode.log");
        std::fs::write(&path, "x\n").unwrap();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let writer = {
            let (path, stop, line) = (path.clone(), stop.clone(), failure_line());
            std::thread::spawn(move || {
                let mut turn = 0_u64;
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    turn += 1;
                    let body = if turn.is_multiple_of(3) { String::new() } else { format!("{}\n{line}\n", "y".repeat(300_000)) };
                    let _ = std::fs::write(&path, body);
                }
            })
        };
        for _ in 0..200 {
            let _ = failure_since(facts(), std::slice::from_ref(&folder), "s1", since);
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        writer.join().unwrap();
        Ok(())
    });
    matrix.end();
}

// ---- an adapter that is held before a Thread has come for it

#[cfg(unix)]
#[test]
fn an_adapter_that_floods_its_output_before_it_answers_initialize_is_not_held_with_all_of_it() {
    use super::warm::{ANSWER, hold, options_for, scratch as warm_scratch};
    let log = warm_scratch("flood", "log");
    // Six million bytes of two-byte lines, and then the answer: a holder that keeps what the adapter said before its answer, line by line, to give it to the
    // Thread that takes it, keeps three million strings.
    let script = format!(
        "IFS= read -r first || exit 1; printf '%s\\n' \"$first\" >> '{}'; yes x | head -c 6000000; sleep 0.3; printf '%s\\n' '{ANSWER}'; sleep 30",
        log.display()
    );
    let holder = hold(options_for(vec!["sh".to_string(), "-c".to_string(), script]));
    let ready = holder.ready();
    if ready.is_some() {
        let code = holder.let_go();
        panic!("a holder kept the six million bytes that an adapter said before its answer and held it (it ended with {code} when it was let go of)");
    }
    assert_eq!(holder.ended_with(), crate::acp::warm::code::NO_START, "the holder says that it did not start what it would have held");
}

#[cfg(unix)]
#[test]
fn a_flood_of_empty_lines_is_read_by_the_holders_ear_in_the_time_of_its_size() {
    use crate::acp::warm::Talk;
    let mut matrix = Matrix::new("warm lines");
    matrix.cell("10 MB of empty lines said by the Thread", 10_000_000, || {
        let mut talk = Talk::default();
        let chunk = vec![b'\n'; 16 << 10];
        let took = cpu_of(|| {
            for _ in 0..600 {
                talk.say(&chunk);
            }
        });
        eprintln!("MEASURE warm | 600 chunks of 16 KiB of empty lines said by the Thread | {} ms of CPU", took.as_millis());
        need(took < slack_for(Duration::from_secs(2)), || format!("took {took:?} of CPU"))
    });
    matrix.cell("10 MB of empty lines said by the adapter while a session is asked for", 10_000_000, || {
        let mut talk = Talk::default();
        talk.say(b"{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"session/load\",\"params\":{}}\n");
        let chunk = vec![b'\n'; 16 << 10];
        let took = cpu_of(|| {
            for _ in 0..600 {
                talk.hear(&chunk);
            }
        });
        eprintln!("MEASURE warm | 600 chunks of 16 KiB of empty lines said by the adapter | {} ms of CPU", took.as_millis());
        need(took < slack_for(Duration::from_secs(2)), || format!("took {took:?} of CPU"))?;
        // The answer that comes after the flood is still the answer.
        talk.hear(b"{\"jsonrpc\":\"2.0\",\"id\":7,\"error\":{\"code\":1,\"message\":\"no\"}}\n");
        need(talk.refused(), || "the refusal after the flood was not seen".to_string())
    });
    matrix.end();
}

// ---- the answer to the request for a session that the agent refuses at the door

/// The refusal that dsh gives when it cannot reach the address of a tool server (the one of `door_unreached`): an error that names no `mcpServers`.
fn cannot_reach(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error",
        "data": {"details": "could not reach the tool server cursio at its address: connection refused"}}})
}

/// The refusal arrives; the Thread asks again with no door, or ends in words once; and what is asked next is answered as the agent would.
fn after_door_refusal(reply: &Value) -> Result<(), String> {
    let Ev::Agent(parsed) = event_of(reply.to_string(), false) else { return Ok(()) };
    let mut talk = Talk::new(dsh());
    up_with(&mut talk, takes_an_address());
    let mut window = Window::default();
    window.take(&mut talk);
    talk.ev(Ev::Agent(parsed));
    window.take(&mut talk);
    for _ in 0..2 {
        let waits = talk.sent.last().is_some_and(|line| line.get("method").is_some() && line.get("id").is_some_and(|id| id.is_u64()));
        if talk.exit.is_some() || window.log.ready || !waits {
            break;
        }
        let asked = last_id(&talk);
        talk.hears(ok(asked, json!({"sessionId": "s1"})));
        window.take(&mut talk);
    }
    let asked_for_a_session = talk.sent_methods().iter().filter(|method| **method == "session/new").count();
    need(asked_for_a_session <= 2, || format!("the session was asked for {asked_for_a_session} times"))?;
    if talk.exit.is_some() {
        need(window.log.over, || "the Thread ended and the window was not told that it is over".to_string())?;
        return need(window.log.items.iter().any(|item| matches!(item, chat::Item::Note { bad: true, .. })), || "the Thread ended and said nothing in words".to_string());
    }
    need(window.log.ready, || format!("the Thread is not ended and not ready: sent {:?}", talk.sent_methods()))?;
    next_goes(&mut talk, &mut window)
}

#[test]
fn the_refusal_of_a_door_is_taken_whatever_part_of_it_is_of_another_kind() {
    let call = 2;
    let mut matrix = Matrix::new("door refusal");
    for (label, message) in [("the words of dsh", cannot_reach(call)), ("a refusal in general", refused(call, "Internal error")), ("a plain error", json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32603, "message": "could not reach the tool server"}}))] {
        let variants = confusions(label, &message, 60);
        let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
        matrix.cell(&format!("{label}, {} variants", variants.len()), size, || judged(&variants, after_door_refusal));
    }
    matrix.end();
}

// ---- the failure of a turn that may pass: the retry loop and its clock

fn after_a_failed_turn(reply: &Value) -> Result<(), String> {
    let mut talk = Talk::new(Options { cwd: own_folder(), ..chatty() });
    talk.engine.tries_again_by(|| true, None);
    talk.up();
    talk.heard();
    let mut window = Window::default();
    talk.says(chat::Input::Say { text: "fix the build".into(), files: vec![] });
    window.take(&mut talk);
    let prompt = last_id(&talk);
    // The failure has the id of the request that is at work, whatever id the variant has.
    let mut reply = reply.clone();
    reply["id"] = json!(prompt);
    let Ev::Agent(parsed) = event_of(reply.to_string(), false) else { return Ok(()) };
    talk.ev(Ev::Agent(parsed));
    window.take(&mut talk);
    // The clock fires twice at the same moment, as a late timer does, and then again after a long time: a turn is sent again at most the times it is allowed.
    for wait in [0, 0, 400, 400, 4_000] {
        talk.later(Duration::from_secs(wait));
        talk.ev(Ev::Tick);
        talk.ev(Ev::Tick);
        window.take(&mut talk);
        need(talk.exit.is_none(), || format!("the Thread ended in the wait: {:?}", talk.exit))?;
        let prompts = talk.sent.iter().filter(|line| line["method"] == "session/prompt").count();
        need(prompts <= 8, || format!("the turn was sent {prompts} times"))?;
        // A turn that is sent again is answered as the agent would answer it.
        if talk.sent.last().is_some_and(|line| line["method"] == "session/prompt") && window.log.working.is_some() {
            let id = last_id(&talk);
            talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
            window.take(&mut talk);
        }
    }
    need(window.log.working.is_none(), || "the Thread says that it works after every turn was answered or given up".to_string())?;
    next_goes(&mut talk, &mut window)
}

#[test]
fn the_failure_of_a_turn_is_taken_whatever_part_of_it_is_of_another_kind_and_a_clock_that_fires_twice_does_no_harm() {
    let mut matrix = Matrix::new("failed turn");
    let call = 2;
    for (label, message) in [
        ("an overload", json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32603, "message": "529 overloaded_error: Overloaded"}})),
        ("a rate limit with its data", json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32603, "message": "429 rate_limit_error", "data": {"details": "retry after 2 seconds", "retry": true}}})),
        ("a refusal that is not to be tried again", refused(call, "invalid api key")),
    ] {
        let variants = confusions(label, &message, 60);
        let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
        matrix.cell(&format!("{label}, {} variants", variants.len()), size, || judged(&variants, after_a_failed_turn));
    }
    matrix.end();
}

// ---- going to another session in a Thread that is up

/// The session that the window asks for is answered; the Thread that stays is as it was, or is the other one, and a message goes.
/// Only the cell below takes it, and that cell is for a Unix.
#[cfg(unix)]
fn after_swap_answer(reply: &Value) -> Result<(), String> {
    let Ev::Agent(parsed) = event_of(reply.to_string(), false) else { return Ok(()) };
    let mut talk = Talk::new(Options { omp_rpc: true, cwd: own_folder(), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(ok(2, json!({"sessionId": "s1"})));
    let mut window = Window::default();
    window.take(&mut talk);
    talk.says(chat::Input::OpenSession { session: "/h/.omp/agent/sessions/--w--/old.jsonl".into() });
    window.take(&mut talk);
    need(talk.sent.last().is_some_and(|line| line["method"] == "session/load"), || format!("the swap did not ask for the session: {:?}", talk.sent_methods()))?;
    talk.ev(Ev::Agent(parsed));
    window.take(&mut talk);
    need(talk.exit.is_none(), || format!("the Thread ended in a swap: {:?}", talk.exit))?;
    // An answer may ask for more (the session that a load made is its own); the agent answers that as it would.
    for _ in 0..3 {
        let waits = talk.sent.last().is_some_and(|line| line.get("method").is_some() && line.get("id").is_some_and(|id| id.is_u64()));
        if !waits || window.log.ready {
            break;
        }
        let asked = last_id(&talk);
        talk.hears(ok(asked, json!({})));
        window.take(&mut talk);
    }
    need(talk.exit.is_none(), || format!("the Thread ended in a swap: {:?}", talk.exit))?;
    need(!window.log.over, || "the Thread says it is over and has not ended".to_string())?;
    next_goes(&mut talk, &mut window)
}

#[cfg(unix)]
#[test]
fn the_answer_to_the_session_that_a_swap_asks_for_is_taken_whatever_part_of_it_is_of_another_kind() {
    let call = {
        let mut talk = Talk::new(Options { omp_rpc: true, cwd: own_folder(), ..chatty() });
        up_with(&mut talk, json!({"loadSession": true}));
        talk.hears(ok(2, json!({"sessionId": "s1"})));
        talk.heard();
        talk.says(chat::Input::OpenSession { session: "/h/.omp/agent/sessions/--w--/old.jsonl".into() });
        last_id(&talk)
    };
    let mut matrix = Matrix::new("swap answer");
    for (label, message) in [
        ("the session as omp keeps it", ok(call, omp_session("anthropic/claude-sonnet-4-5", "auto", &["low", "high"], "plan"))),
        ("nothing said", ok(call, json!({}))),
        ("only options", ok(call, json!({"configOptions": omps_options()["configOptions"].clone()}))),
        ("a refusal", refused(call, "no such file")),
        ("a session that another program holds", refused(call, "session is held by another process")),
    ] {
        let variants = confusions(label, &message, 60);
        let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
        matrix.cell(&format!("{label}, {} variants", variants.len()), size, || judged(&variants, after_swap_answer));
    }
    matrix.end();
}
