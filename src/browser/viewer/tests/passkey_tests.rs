//! A page that speaks of a passkey or a security key (`t3` of `build97_p3_threads_browser_computers`): the block cannot see the refusal that such a page
//! gets, so a page that stood at one address for five seconds is read once, and the window is told when the page asks for a key and offers a way to sign
//! in. The time is given to the check as an argument, so nothing here waits; the browser is a pretend one on a pair of pipes.

#[cfg(unix)]
use super::*;

/// A browser with one page that says `words` when its text is asked for. Every call it is given is kept.
#[cfg(unix)]
fn page_saying(calls: Calls, words: &'static str) -> Arc<Cdp> {
    let (cdp, _thread) = crate::browser_protocol::tests::pretend_browser(move |asked| {
        lock(&calls).push(asked.clone());
        let id = asked["id"].clone();
        match asked["method"].as_str() {
            Some("Runtime.evaluate") => vec![json!({"id": id, "result": {"result": {"type": "string", "value": words}}})],
            _ => vec![json!({"id": id, "result": {}})],
        }
    });
    cdp
}

/// The two ends of what a view says: the host's `out` and what a window reads of it.
#[cfg(unix)]
fn wire() -> (Arc<Mutex<UnixStream>>, mpsc::Receiver<Message>) {
    let (ours, theirs) = UnixStream::pair().expect("a pair");
    let (tx, messages) = mpsc::channel();
    std::thread::spawn(move || {
        stream::read_messages(theirs, |message| tx.send(message).is_ok());
    });
    (Arc::new(Mutex::new(ours)), messages)
}

#[cfg(unix)]
fn passkeys(messages: &mpsc::Receiver<Message>, for_how_long: Duration) -> Vec<String> {
    let until = Instant::now() + for_how_long;
    let mut told = Vec::new();
    while Instant::now() < until {
        if let Ok(Message { header: Header::Passkey { url }, .. }) = messages.recv_timeout(Duration::from_millis(50)) {
            told.push(url);
        }
    }
    told
}

#[cfg(unix)]
#[test]
fn a_page_that_stood_for_five_seconds_and_speaks_of_a_passkey_beside_a_way_to_sign_in_is_told_to_the_window_once() {
    let calls: Calls = Arc::default();
    let host = host_of(page_saying(calls.clone(), "Welcome back. Sign in with a passkey, or use your password."));
    let (out, messages) = wire();
    let (mut dwell, page, start) = (passkey::Dwell::default(), "https://accounts.example.com/signin", Instant::now());
    host.watch_for_a_key(&mut dwell, page, start, "S1", &out);
    host.watch_for_a_key(&mut dwell, page, start + passkey::DWELL - Duration::from_millis(1), "S1", &out);
    assert!(calls_of(&calls, "Runtime.evaluate").is_empty(), "a page that has not stood is not read");
    host.watch_for_a_key(&mut dwell, page, start + passkey::DWELL, "S1", &out);
    host.watch_for_a_key(&mut dwell, page, start + passkey::DWELL * 3, "S1", &out);
    assert_eq!(passkeys(&messages, Duration::from_millis(400)), vec![page.to_string()], "told once, with the address that was read");
    assert_eq!(calls_of(&calls, "Runtime.evaluate").len(), 1, "and read once");
    let asked = calls_of(&calls, "Runtime.evaluate");
    assert!(asked[0]["params"]["expression"].as_str().is_some_and(|js| js.contains("innerText") && js.contains("40000")), "{asked:?}");
}

#[cfg(unix)]
#[test]
fn a_page_that_does_not_speak_of_a_key_is_read_once_and_nothing_is_told() {
    let calls: Calls = Arc::default();
    let host = host_of(page_saying(calls.clone(), "Sign in with your password. Passwords are saved."));
    let (out, messages) = wire();
    let (mut dwell, page, start) = (passkey::Dwell::default(), "https://example.com/login", Instant::now());
    host.watch_for_a_key(&mut dwell, page, start, "S1", &out);
    host.watch_for_a_key(&mut dwell, page, start + passkey::DWELL, "S1", &out);
    assert!(passkeys(&messages, Duration::from_millis(300)).is_empty());
    assert_eq!(calls_of(&calls, "Runtime.evaluate").len(), 1);
}

#[cfg(unix)]
#[test]
fn what_is_not_a_web_page_is_never_read() {
    let calls: Calls = Arc::default();
    let host = host_of(page_saying(calls.clone(), "Sign in with a passkey"));
    let (out, messages) = wire();
    let (mut dwell, start) = (passkey::Dwell::default(), Instant::now());
    for page in ["about:blank", "file:///tmp/signin.html", "data:text/html,sign in passkey", ""] {
        host.watch_for_a_key(&mut dwell, page, start, "S1", &out);
        host.watch_for_a_key(&mut dwell, page, start + passkey::DWELL * 2, "S1", &out);
    }
    assert!(passkeys(&messages, Duration::from_millis(300)).is_empty());
    assert!(calls_of(&calls, "Runtime.evaluate").is_empty(), "nothing was asked of a page that is not a web page");
}

#[cfg(unix)]
#[test]
fn a_page_that_cannot_be_read_is_told_of_to_nobody() {
    let (cdp, _thread) = crate::browser_protocol::tests::pretend_browser(|asked| {
        let id = asked["id"].clone();
        vec![json!({"id": id, "error": {"code": -32000, "message": "the page went"}})]
    });
    let host = host_of(cdp);
    let (out, messages) = wire();
    let (mut dwell, page, start) = (passkey::Dwell::default(), "https://accounts.example.com/signin", Instant::now());
    host.watch_for_a_key(&mut dwell, page, start, "S1", &out);
    host.watch_for_a_key(&mut dwell, page, start + passkey::DWELL, "S1", &out);
    assert!(passkeys(&messages, Duration::from_millis(300)).is_empty());
}
