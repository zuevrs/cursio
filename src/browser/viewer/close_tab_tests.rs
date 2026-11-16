//! Closing the tab that a window looks at (`Host::close_tab`): the view goes on with another tab, and the look for the tab in use that the pump of a view makes at
//! every turn (`session_in_use`) is never told that a session is gone while the tab is being closed (an `Err` of it ends the view with a failed card). The same is
//! said of the aim at a tab (`aim`), which a closing can come in the middle of.
//!
//! The browser is the far end of a pair of pipes, and a thread there answers as a Chromium does while it closes a page: it goes on listing the page for a while,
//! it gives a session for it, and every call on a session of it is refused with `Session with given id not found`. It is made of the pipes of the standard
//! library, so it runs on every system (`pretend_browser` of the host's own tests is a Unix one).

use super::*;
use std::sync::atomic::AtomicBool;

/// How long a test waits for the thread that closes a tab, or for the browser to be told to: it never takes this long, and a hung test is a failed one.
const WAIT: Duration = Duration::from_secs(30);

/// An end of a pipe as the plain file that a `Cdp` reads and writes.
#[cfg(unix)]
fn file_of(end: impl Into<std::os::fd::OwnedFd>) -> std::fs::File {
    std::fs::File::from(end.into())
}

#[cfg(windows)]
fn file_of(end: impl Into<std::os::windows::io::OwnedHandle>) -> std::fs::File {
    std::fs::File::from(end.into())
}

/// What the pretend browser keeps, for a test to look at and to change.
#[derive(Default)]
struct Ledger {
    /// The page that it was told to close, once it has been.
    closing: Mutex<Option<String>>,
    /// Set by a test: the browser stops listing the page that it was told to close.
    gone: AtomicBool,
    /// How many sessions it has given.
    sessions: std::sync::atomic::AtomicUsize,
}

/// What it says to one thing it is asked: two pages, `T1` and `T2`; a session is named by its page and a number (`T2.0`).
fn answer(ledger: &Ledger, told: &mpsc::Sender<()>, asked: &Value) -> Vec<Value> {
    let id = asked["id"].clone();
    let closing = lock(&ledger.closing).clone();
    // A page that has been told to close has no session any more, whichever the session was given before or after.
    if let Some(session) = asked["sessionId"].as_str()
        && closing.as_deref().is_some_and(|page| session.split('.').next() == Some(page))
    {
        return vec![json!({"id": id, "error": {"code": -32001, "message": "Session with given id not found."}})];
    }
    let result = match asked["method"].as_str().unwrap_or("") {
        "Target.getTargets" => {
            let gone = ledger.gone.load(Ordering::SeqCst);
            let listed: Vec<Value> = ["T1", "T2"]
                .into_iter()
                .filter(|page| !(gone && closing.as_deref() == Some(*page)))
                .map(|page| json!({"targetId": page, "type": "page", "title": page, "url": format!("https://example.com/{page}")}))
                .collect();
            json!({"targetInfos": listed})
        }
        "Target.attachToTarget" => {
            let page = asked["params"]["targetId"].as_str().unwrap_or("");
            let number = ledger.sessions.fetch_add(1, Ordering::SeqCst);
            json!({"sessionId": format!("{page}.{number}")})
        }
        "Target.closeTarget" => {
            *lock(&ledger.closing) = asked["params"]["targetId"].as_str().map(str::to_string);
            let _ = told.send(());
            json!({"success": true})
        }
        _ => json!({}),
    };
    vec![json!({"id": id, "result": result})]
}

/// A browser that is not one, and the connection to it.
fn pretend_browser(ledger: Arc<Ledger>, told: mpsc::Sender<()>) -> Arc<Cdp> {
    let (read_at_it, write_to_it) = std::io::pipe().expect("a pipe");
    let (read_from_it, write_at_it) = std::io::pipe().expect("a pipe");
    let cdp = Cdp::new(file_of(write_to_it), file_of(read_from_it));
    let (mut it_reads, mut it_writes) = (file_of(read_at_it), file_of(write_at_it));
    std::thread::spawn(move || {
        let mut splitter = Splitter::default();
        let mut buffer = [0_u8; 4096];
        while let Ok(got) = it_reads.read(&mut buffer) {
            if got == 0 {
                break;
            }
            for message in splitter.feed(&buffer[..got]) {
                let asked: Value = serde_json::from_slice(&message).expect("json");
                for reply in answer(&ledger, &told, &asked) {
                    let mut bytes = serde_json::to_vec(&reply).expect("json");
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

/// A host over the pretend browser, with the two pages in the order they were seen and the first of them the tab in use, as a view that has just opened has it.
fn host_over(cdp: Arc<Cdp>) -> Arc<Host> {
    Arc::new(Host {
        cdp,
        state: Mutex::new(State {
            tab: Some(Tab { target: "T1".into(), session: "T1.0".into() }),
            refs: vec![7],
            names: vec!["Continue".into()],
            seen: vec!["T1".into(), "T2".into()],
            notes: Vec::new(),
        }),
        order: Mutex::new(vec!["T1".into(), "T2".into()]),
        profile: "close-tab-test".to_string(),
        pid: 0,
        headed: false,
        product: "Pretend/1".to_string(),
        turn: Mutex::new(()),
        log: Mutex::new(AgentLog::default()),
        watching: AtomicUsize::new(0),
        working: AtomicUsize::new(0),
        stopping: AtomicBool::new(false),
        used: Mutex::new(Instant::now()),
    })
}

#[test]
fn a_look_for_the_tab_in_use_while_it_is_being_closed_finds_the_other_tab_and_is_told_of_no_fault() {
    let ledger = Arc::new(Ledger::default());
    let (told, closed) = mpsc::channel();
    let host = host_over(pretend_browser(ledger.clone(), told));
    assert_eq!(host.session_in_use(), Ok("T1.0".to_string()), "the view looks at the first tab");

    // The closing waits, as it does, for the browser to stop listing the page: it goes on in a thread of its own, and the browser keeps the page in its list.
    let closer = {
        let host = host.clone();
        std::thread::spawn(move || host.close_tab(Some(1)))
    };
    closed.recv_timeout(WAIT).expect("the browser was told to close the first tab");

    // What the pump of a view asks at every turn, while the browser still lists the page and has no session for it: the first answer that is not the session of
    // the page that is being closed (it is that one until the closing has cleared the tab in use).
    let began = Instant::now();
    let looked = loop {
        let looked = host.session_in_use();
        if looked != Ok("T1.0".to_string()) || began.elapsed() > WAIT {
            break looked;
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    assert!(
        looked.as_ref().is_ok_and(|session| session.starts_with("T2.")),
        "the view moves to the other tab, and its look for the tab in use is told of no fault: {looked:?}"
    );

    ledger.gone.store(true, Ordering::SeqCst);
    assert_eq!(closer.join().expect("the closing ended"), Ok("closed; 1 tab left".to_string()));
    let after = host.session_in_use();
    assert!(after.as_ref().is_ok_and(|session| session.starts_with("T2.")), "and it goes on with the other tab when the first is gone: {after:?}");
    assert!(lock(&host.state).refs.is_empty(), "what the numbers of the first tab stood for is not kept for the other");
}

#[test]
fn a_view_that_is_aimed_at_a_tab_that_is_closed_under_it_goes_on_while_the_tab_in_use_is_another() {
    let ledger = Arc::new(Ledger::default());
    let (told, _closed) = mpsc::channel();
    let host = host_over(pretend_browser(ledger.clone(), told));
    // The browser has been told to close the first tab, whose session the view had taken for its aim, and the use has moved to the second tab.
    *lock(&ledger.closing) = Some("T1".to_string());
    lock(&host.state).tab = Some(Tab { target: "T2".into(), session: "T2.0".into() });
    assert_eq!(host.aim("T1.0", (800, 600), 70), Ok(()), "a session that is gone with its tab is no end of the view: its next turn aims at the tab in use");
    // The tab in use is the one whose session is gone, and no closing moved the use from it: that is the end of the view, with the words of the browser.
    lock(&host.state).tab = Some(Tab { target: "T1".into(), session: "T1.0".into() });
    assert_eq!(host.aim("T1.0", (800, 600), 70), Err("Session with given id not found.".to_string()));
}

#[test]
fn closing_a_tab_that_is_not_looked_at_leaves_the_view_with_the_tab_and_the_session_it_had() {
    let ledger = Arc::new(Ledger::default());
    let (told, _closed) = mpsc::channel();
    let host = host_over(pretend_browser(ledger.clone(), told));
    // The browser stops listing the second tab as soon as it is told to close it.
    ledger.gone.store(true, Ordering::SeqCst);
    assert_eq!(host.close_tab(Some(2)), Ok("closed; 1 tab left".to_string()));
    assert_eq!(host.session_in_use(), Ok("T1.0".to_string()), "the first tab is looked at still, by the session that it had");
    assert_eq!(ledger.sessions.load(Ordering::SeqCst), 0, "and no session was asked for on the way");
    assert_eq!(lock(&host.state).refs, [7], "what the numbers stood for is kept");
}
