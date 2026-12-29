//! The start of the host of a profile, and what the host says while it is busy: three things that a second command at the same moment used to get wrong. Each is held here with a stand-in for the
//! browser (a pair of pipes with a thread on the far end, a socket that a thread of this process listens at) and with no browser and no network, on every system:
//! - two starts of one profile at one instant make one host (`start_once`), and not two, of which the second took the socket of the first away;
//! - a `ping` and a `status` are answered within a bound while a command of an agent holds the turn (`answer_within`), with `busy`, and do not wait for as long as that command lasts;
//! - a call to the browser that is never answered does not hold the lock of what the host remembers (`Host::tab`), so that nothing else that needs it waits for the call to be given up on.

use super::*;
use crate::testkit::slack_for;
use std::sync::Barrier;
use std::sync::atomic::AtomicUsize;

#[cfg(unix)]
fn file_of(end: impl Into<std::os::fd::OwnedFd>) -> std::fs::File {
    std::fs::File::from(end.into())
}

#[cfg(windows)]
fn file_of(end: impl Into<std::os::windows::io::OwnedHandle>) -> std::fs::File {
    std::fs::File::from(end.into())
}

/// A browser that is not one, on every system: what it is asked arrives on one pipe and what it says goes back on another, each message and then a zero byte, as the real one's do. `answer` says
/// what it says to each question; a question that it says nothing to is one that is never answered.
fn stand_in(answer: impl Fn(&Value) -> Vec<Value> + Send + 'static) -> Arc<Cdp> {
    let (mut it_reads, to_it) = std::io::pipe().expect("a pipe");
    let (from_it, mut it_writes) = std::io::pipe().expect("a pipe");
    let cdp = Cdp::new(file_of(to_it), file_of(from_it));
    std::thread::spawn(move || {
        let mut splitter = Splitter::default();
        let mut buffer = [0_u8; 4096];
        while let Ok(got) = it_reads.read(&mut buffer) {
            if got == 0 {
                break;
            }
            for message in splitter.feed(&buffer[..got]) {
                let Ok(asked) = serde_json::from_slice::<Value>(&message) else { continue };
                for reply in answer(&asked) {
                    let mut bytes = serde_json::to_vec(&reply).expect("JSON");
                    bytes.push(0);
                    if it_writes.write_all(&bytes).is_err() {
                        return;
                    }
                }
            }
        }
    });
    cdp
}

/// A host over `cdp` as the commands see it, with `tab` as the page that is being used.
fn host_with(cdp: Arc<Cdp>, tab: Option<Tab>) -> Arc<Host> {
    Arc::new(Host {
        cdp,
        state: Mutex::new(State { tab, refs: Vec::new(), names: Vec::new(), seen: Vec::new(), notes: Vec::new() }),
        order: Mutex::new(Vec::new()),
        profile: "test".to_string(),
        pid: 0,
        headed: false,
        product: "Pretend/1".to_string(),
        turn: Mutex::new(()),
        log: Mutex::new(viewer::AgentLog::default()),
        watching: AtomicUsize::new(0),
        working: AtomicUsize::new(0),
        stopping: AtomicBool::new(false),
        used: Mutex::new(Instant::now()),
    })
}

/// A process that is over already: what a start is left with when it asks the socket before it asks the process, as it does.
fn finished_process() -> std::process::Child {
    let mut command = if cfg!(windows) {
        let mut command = std::process::Command::new("cmd");
        command.args(["/C", "exit", "0"]);
        command
    } else {
        std::process::Command::new("true")
    };
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("a process that ends at once")
}

/// A host as a start finds it: a socket at the place of the profile's that answers every command that the browser is there, until `done` is set.
fn answer_as_host(profile: &str, done: &Arc<AtomicBool>) {
    let path = socket_for(profile);
    let listener = crate::peer::bind_private(&path).expect("the socket of a host");
    listener.set_nonblocking(true).expect("a socket that does not wait");
    let done = done.clone();
    std::thread::spawn(move || {
        while !done.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream::read_line(&mut stream, MOST_COMMAND);
                    let _ = write_answer(&mut stream, &Answer { ok: true, text: "here".to_string() });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    });
}

#[test]
fn two_starts_of_one_profile_at_one_instant_make_one_host() {
    // The race is a matter of a moment, so it is run again and again, each time for a profile of its own.
    for round in 0..50 {
        let profile = format!("r{round}");
        let made = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(AtomicBool::new(false));
        let together = Arc::new(Barrier::new(2));
        let starts: Vec<_> = (0..2)
            .map(|_| {
                let (profile, made, done, together) = (profile.clone(), made.clone(), done.clone(), together.clone());
                std::thread::spawn(move || {
                    together.wait();
                    start_once(&profile, slack_for(Duration::from_secs(20)), |_, _| {
                        made.fetch_add(1, Ordering::SeqCst);
                        // A process takes a moment before it listens at its socket: a start that asks in that moment is answered by nobody.
                        std::thread::sleep(Duration::from_millis(30));
                        answer_as_host(&profile, &done);
                        Ok(finished_process())
                    })
                })
            })
            .collect();
        let ended: Vec<Result<(), String>> = starts.into_iter().map(|start| start.join().expect("a start does not panic")).collect();
        done.store(true, Ordering::SeqCst);
        assert!(ended.iter().all(Result::is_ok), "round {round}: {ended:?}");
        assert_eq!(made.load(Ordering::SeqCst), 1, "round {round}: a host was made by each of the two starts of one profile");
    }
}

#[test]
fn a_start_that_cannot_have_the_claim_in_time_says_so_in_words_and_starts_nothing() {
    let profile = "held";
    let dir = data_for(profile);
    std::fs::create_dir_all(&dir).expect("the folder of the profile");
    let held = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("start.lock")).expect("the file of the claim");
    if !matches!(crate::os_socket::try_lock(&held), crate::os_socket::Lock::Taken) {
        // A place that has no locks: nothing is claimed there, and nothing is waited for.
        return;
    }
    let made = AtomicUsize::new(0);
    let began = Instant::now();
    let ended = start_once(profile, Duration::from_millis(300), |_, _| {
        made.fetch_add(1, Ordering::SeqCst);
        Ok(finished_process())
    });
    let took = began.elapsed();
    crate::os_socket::unlock(&held);
    let words = ended.expect_err("a start that was given the time it waited for the claim and no more");
    assert!(!words.trim().is_empty(), "a start that is refused says why");
    assert_eq!(made.load(Ordering::SeqCst), 0, "a start that does not hold the claim starts nothing");
    assert!(took < slack_for(Duration::from_secs(5)), "{took:?}");
}

#[test]
fn the_claim_on_a_start_is_let_go_of_when_the_start_is_over() {
    let done = Arc::new(AtomicBool::new(false));
    let ended = start_once("again", slack_for(Duration::from_secs(20)), |_, _| {
        answer_as_host("again", &done);
        Ok(finished_process())
    });
    done.store(true, Ordering::SeqCst);
    assert_eq!(ended, Ok(()));
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(data_for("again").join("start.lock")).expect("the file of the claim");
    assert!(!matches!(crate::os_socket::try_lock(&file), crate::os_socket::Lock::Busy), "nobody holds the claim of a start that is over");
    crate::os_socket::unlock(&file);
}

#[test]
fn a_ping_and_a_status_are_answered_within_a_bound_while_a_command_of_an_agent_holds_the_turn() {
    let cdp = stand_in(|asked| {
        let id = asked["id"].clone();
        match asked["method"].as_str() {
            Some("Target.getTargets") => vec![json!({"id": id, "result": {"targetInfos": [{"targetId": "T1", "type": "page"}]}})],
            _ => vec![json!({"id": id, "result": {}})],
        }
    });
    let host = host_with(cdp, None);
    let within = Duration::from_millis(300);
    // With nobody at the turn, a ping says that the browser is there and a status says what it is, as they always did.
    assert_eq!(answer_within(&host, Cmd::Ping, within).text, "here");
    let free = answer_within(&host, Cmd::Status, within);
    assert!(free.ok && free.text.starts_with("Pretend/1"), "{}", free.text);

    // A command of an agent is at the turn, and is there for as long as this test says.
    let turn = lock(&host.turn);
    let asked: Vec<_> = [Cmd::Ping, Cmd::Status]
        .into_iter()
        .map(|cmd| {
            let (tx, rx) = mpsc::channel();
            let (host, sent) = (host.clone(), cmd.clone());
            std::thread::spawn(move || {
                let _ = tx.send(answer_within(&host, sent, within));
            });
            (cmd, rx)
        })
        .collect();
    let heard: Vec<_> = asked.into_iter().map(|(cmd, rx)| (cmd, rx.recv_timeout(slack_for(Duration::from_secs(3))))).collect();
    // The turn is given up before anything is asserted, so that a thread that is still waiting for it ends whatever the answers were.
    drop(turn);
    for (cmd, answer) in heard {
        let answer = answer.unwrap_or_else(|_| panic!("{cmd:?} was not answered while a command of an agent was at the turn"));
        assert!(answer.text.starts_with(BUSY), "{cmd:?}: {}", answer.text);
        // The browser is there for a ping, busy as it is; a status that was not given is not a status.
        assert_eq!(answer.ok, cmd == Cmd::Ping, "{cmd:?}: {}", answer.text);
    }
    // And when the turn is free again it is as it was.
    let again = answer_within(&host, Cmd::Status, within);
    assert!(again.ok && again.text.starts_with("Pretend/1"), "{}", again.text);
}

#[test]
fn a_call_to_the_browser_that_is_never_answered_does_not_hold_what_the_host_remembers() {
    // One host has a tab (the tab is asked whether it is alive), the other has none (the browser is asked for its pages). Each question reaches the stand-in, which says nothing to it.
    for with_tab in [true, false] {
        let (asked_tx, asked) = mpsc::channel::<String>();
        let cdp = stand_in(move |question| {
            let _ = asked_tx.send(question["method"].as_str().unwrap_or("").to_string());
            Vec::new()
        });
        let host = host_with(cdp.clone(), with_tab.then(|| Tab { target: "T1".into(), session: "S1".into() }));
        let using = {
            let host = host.clone();
            std::thread::spawn(move || host.tab())
        };
        let question = asked.recv_timeout(slack_for(Duration::from_secs(10))).expect("the browser is asked something");
        // The call is waiting for an answer that does not come: what the host remembers is free to everything else for as long as it waits.
        let until = Instant::now() + slack_for(Duration::from_secs(1));
        let free = loop {
            if !matches!(host.state.try_lock(), Err(std::sync::TryLockError::WouldBlock)) {
                break true;
            }
            if Instant::now() >= until {
                break false;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        // The call is ended before anything is asserted, so that the thread that made it ends whatever was found.
        cdp.mark_gone();
        assert!(using.join().expect("the call does not panic").is_err());
        assert!(free, "the lock of the state was held while the browser was asked `{question}` (a tab: {with_tab})");
    }
}

#[test]
fn a_status_that_found_the_browser_at_work_is_a_browser_that_works_and_any_other_failure_is_none() {
    // The page of settings tries the browser and says what it answered: a browser that is at work for an agent answers that it is busy, and that is no failure.
    let host = host_with(stand_in(|asked| vec![json!({"id": asked["id"].clone(), "result": {}})]), None);
    let turn = lock(&host.turn);
    let busy = answer_within(&host, Cmd::Status, Duration::from_millis(100));
    drop(turn);
    assert!(!busy.ok && busy.text.starts_with(BUSY), "{}", busy.text);
    assert_eq!(product_of(busy), Ok(String::new()), "a browser that is at work for an agent works");
    let up = Answer { ok: true, text: "Chrome/131.0.6778.204 \u{b7} default \u{b7} 2 tabs".to_string() };
    assert_eq!(product_of(up), Ok("Chrome/131.0.6778.204".to_string()));
    let down = Answer { ok: false, text: "no page is open".to_string() };
    assert_eq!(product_of(down), Err("no page is open".to_string()));
}
