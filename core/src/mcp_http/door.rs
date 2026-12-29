//! The door itself: a listener on the loopback address for one Thread, and what is done with each connection that knocks.
//!
//! Each connection is one request and one answer (`wire::respond` ends it), read on a thread of its own, so that a tool that waits (a pane
//! that is waited for, a question that a person is asked) holds one connection and nothing else. The tools are the ones `cursio mcp` serves:
//! the message goes to `mcp::Server::answer`, the same function that serves the stdio server, so every refusal that holds there holds here.
//!
//! The one exception is the stream that the protocol lets a client open with a GET for events (`stream_notices`): the door says on it, and only
//! on it, that its list of tools changed (`notifications/tools/list_changed`), which is how a client that was lent a window after it began, or
//! had it taken back, asks for the list again without being told by a person. It is asked of who knocks as every request is, it carries no
//! tool, no answer and no word of what is lent, and it gives a client no right that a call does not already have to be given.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::access::{Access, Key, Verdict};
use super::wire::{self, Has, Head, Refused};
use crate::mcp::ask::Asker;
use crate::mcp::window::{Lent, held_until};
use crate::mcp::{Cancel, Options, Runner, Server, Spawner};

/// The path that the tools are served at.
pub const PATH: &str = "/mcp";

/// How long a client has to send the whole of a request: a connection that is slower is cut.
pub const READ_WITHIN: Duration = Duration::from_secs(10);

/// The most that a body may be: a request of more is told so and its body is not read.
pub const MOST_BODY: usize = 1 << 20;

/// How many connections a door serves at once.
pub const MOST_LIVE: usize = 32;

/// How long a call may wait at the door before it ends with a RESULT that says it is still going (build90 q1): 10 s under the 60 s after which
/// dsh gives a call up (its `toolCallTimeoutMs`, which `session/new` cannot change) and tells its model an error. What a call that is cut here
/// says, and what becomes of a question that is asked of the person, is `mcp::hold` and `mcp::ask`. The hold changes nothing that is checked of
/// who knocks (the host, no origin, the key, the bounds of the body, the 32 connections): it only decides when an answer is written.
pub const HOLD: Duration = Duration::from_secs(50);

/// How often a call that waits, and a stream that is open, look whether the door was closed and whether the client is still there.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// How many streams of events a door keeps open at once: a client opens one, and one that opens another each time it connects again does not take the places of the calls.
pub const MOST_STREAMS: usize = 4;

/// How often an open stream asks the window whether it is lent: once in two seconds (the stdio server of an agent looks oftener, `mcp::WINDOW_LOOK_EVERY`), often enough that a client has the tool soon
/// after the person said Go in the Thread, and seldom enough that the window's process, which is asked nothing else, is not kept busy by every door that is open.
pub const WATCH_EVERY: Duration = Duration::from_secs(2);

/// How long an open stream says nothing before it says a comment, so that a client that is gone is found out by the write that fails, and a client that waits is told that the door is there.
const KEEP_ALIVE: Duration = Duration::from_secs(20);

/// What an open stream says when the list of tools changed: the notification that the protocol names, and nothing in it of what changed.
const LIST_CHANGED: &str = r#"{"jsonrpc":"2.0","method":"notifications/tools/list_changed"}"#;

/// The hold that a door is given: `HOLD`, or what `CURSIO_DOOR_HOLD_MS` says in milliseconds, for a script that must not wait fifty seconds for a
/// long question (never over `HOLD` and never under 50 ms). The ONE place that reads the variable, once for the process, as
/// `server_light::light_after` reads its own; nothing else reads it. A test that wants another hold gives its door `Limits { hold, .. }`, or, where the engine
/// opens the door, `lowered_for_this_test`.
pub fn hold() -> Duration {
    #[cfg(any(test, test_support))]
    if let Some(lowered) = LOWERED.with(std::cell::Cell::get) {
        return lowered;
    }
    static FROM_ENV: std::sync::OnceLock<Duration> = std::sync::OnceLock::new();
    *FROM_ENV.get_or_init(|| hold_from(std::env::var("CURSIO_DOOR_HOLD_MS").ok().as_deref()))
}

/// The hold that the words of the variable ask for: `HOLD` for none or for words that are no number of milliseconds, and else the number,
/// kept between 50 ms and `HOLD` (a longer hold than the client's patience would bring back what it is for).
pub(super) fn hold_from(milliseconds: Option<&str>) -> Duration {
    milliseconds
        .and_then(|ms| ms.trim().parse::<u64>().ok())
        .map_or(HOLD, |ms| Duration::from_millis(ms).clamp(Duration::from_millis(50), HOLD))
}

#[cfg(any(test, test_support))]
thread_local! {
    /// The hold that the doors opened by this thread are given while a test has lowered it (a test runs on a thread of its own, and the
    /// engine that opens its door runs on that thread).
    static LOWERED: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
}

/// Lowers the hold of the doors that this thread opens until the guard is dropped.
#[cfg(any(test, test_support))]
pub fn lowered_for_this_test(hold: Duration) -> impl Drop {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            LOWERED.with(|lowered| lowered.set(None));
        }
    }
    LOWERED.with(|lowered| lowered.set(Some(hold)));
    Restore
}

/// What a test makes the computer refuse when a door is opened. None of these happens on a computer that works, so the words that a person
/// reads when one does (`No tools`, and why, in the footer) could never be read in a test without it.
#[cfg(any(test, test_support))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The system gives no port to listen on (a sandbox that forbids listening says `permission was denied`).
    Port,
    /// The system gives no random numbers for the key.
    RandomNumbers,
    /// The system cannot say where this program is.
    Program,
}

#[cfg(any(test, test_support))]
thread_local! {
    /// What the doors opened by this thread are refused while a test has asked for it (the engine that opens its door runs on the test's thread).
    static REFUSED: std::cell::Cell<Option<Refusal>> = const { std::cell::Cell::new(None) };
}

/// Has the computer refuse `refusal` to the doors that this thread opens until the guard is dropped.
#[cfg(any(test, test_support))]
pub fn refused_for_this_test(refusal: Refusal) -> impl Drop {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            REFUSED.with(|refused| refused.set(None));
        }
    }
    REFUSED.with(|refused| refused.set(Some(refusal)));
    Restore
}

/// Whether the computer is made to refuse `refusal` now.
#[cfg(any(test, test_support))]
fn is_refused(refusal: Refusal) -> bool {
    REFUSED.with(std::cell::Cell::get) == Some(refusal)
}

/// What a person is told when the system gives no random numbers for the key: a clause for after a colon, in the words of the address.
const NO_RANDOM_NUMBERS: &str = "this computer gave no random numbers to keep the address private";

/// The bounds of a door. The usual ones are the constants above; a test that waits for a slow client does not wait ten seconds.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub read_within: Duration,
    pub most_body: usize,
    pub most_live: usize,
    /// How long a call waits before it ends with the result that says it is still going (`hold`).
    pub hold: Duration,
    /// How often an open stream asks the window whether it is lent (`WATCH_EVERY`): never oftener than the door looks at its streams (`LOOK_EVERY`).
    pub watch_every: Duration,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { read_within: READ_WITHIN, most_body: MOST_BODY, most_live: MOST_LIVE, hold: hold(), watch_every: WATCH_EVERY }
    }
}

/// What a door is asked to be.
#[derive(Clone, Debug, Default)]
pub struct Wish {
    /// What `cursio mcp` is given on its command line to say which tools (`ToolScope::serve_args`, without its first word).
    pub args: Vec<String>,
    /// The pane that the Thread is in, whose own panes the tools never work (`Server::in_pane`): none, for the pane the environment says.
    pub pane: Option<u32>,
    /// Who the tool that asks the person (`ask_user_question`) puts its questions to: the Thread, for an agent whose card says it has no question
    /// tool of its own. None for every other: the tool is not listed, and is not one of this door's.
    pub asker: Option<Arc<dyn Asker>>,
}

/// What the listener, the connections and the door's owner share.
struct Shared {
    // rmcp opens its stream of list changes only for a session. This id is
    // independent of the bearer and never grants access to the door.
    events_id: Option<String>,
    /// Wake a client that consumes invalidations only on the next catalog read.
    wake_catalog: Mutex<Option<Box<dyn Fn() + Send>>>,
    catalog_changed: AtomicBool,
    assistant_notice: Mutex<Option<[bool; crate::mcp::assistant::NAMES.len()]>>,
    server: Server,
    address: SocketAddr,
    /// Who may use the door: its name, and the key that was made for it.
    access: Access,
    limits: Limits,
    /// Whether the door is shut. The window of the door is asked of only while this is not set (`open_with_window`).
    closed: Arc<AtomicBool>,
    /// How many connections are being served.
    live: AtomicUsize,
    /// How many of them are streams of events that are open (`MOST_STREAMS`).
    streams: AtomicUsize,
    /// The calls that are being worked on, by the id the client gave each, to take back one that the client cancels.
    working: Mutex<HashMap<String, Cancel>>,
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Shared {
    fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// Shuts the door: the listener stops, and what is being worked on is taken back.
    fn close(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        for cancel in locked(&self.working).values() {
            cancel.store(true, Ordering::SeqCst);
        }
        // The thread that listens is in `accept`: a knock of our own wakes it, and it sees that the door is shut and lets go of the port.
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_millis(500));
    }

    /// Takes back the call that the client named by its id, if it is being worked on.
    fn take_back(&self, id: &Value) {
        if let Some(cancel) = locked(&self.working).get(&id.to_string()) {
            cancel.store(true, Ordering::SeqCst);
        }
    }
}

/// The door of one Thread: open from `open` until it is dropped or closed, which is when the Thread, or its agent's process, ends.
pub struct Door {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for Door {
    /// Where it is, and nothing of its key.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "Door({})", self.shared.address)
    }
}

impl Door {
    /// Where the tools are, as an address that a client is told: the loopback address, the port that was picked, the path.
    pub fn url(&self) -> String {
        format!("http://{}{PATH}", self.shared.address)
    }

    /// The server as the request that begins a session names it (ACP's `McpServerHttp`): the address and the key, in the one header that
    /// carries it. This is the one place that the key is put in words, and what is made of it goes to the agent and to nobody else.
    pub fn entry(&self, name: &str) -> Value {
        json!({
            "type": "http",
            "name": name,
            "url": self.url(),
            "headers": [{"name": "Authorization", "value": format!("Bearer {}", self.shared.access.key().reveal())}],
        })
    }

    pub fn wake_after_notice(&self, wake: impl Fn() + Send + 'static) {
        *locked(&self.shared.wake_catalog) = Some(Box::new(wake));
    }

    pub fn assistant_notice(&self) -> Option<[bool; crate::mcp::assistant::NAMES.len()]> {
        *locked(&self.shared.assistant_notice)
    }

    pub fn take_notice(&self) -> bool {
        !self.is_closed() && self.shared.catalog_changed.swap(false, Ordering::AcqRel)
    }

    /// Whether the door has been shut.
    pub fn is_closed(&self) -> bool {
        self.shared.is_closed()
    }

    /// Shuts the door now: what is being worked on is taken back, and the port is let go of in a moment. A door that is dropped is shut the
    /// same way; the engine only drops it.
    #[cfg(any(test, test_support))]
    pub fn close(&self) {
        self.shared.close();
    }

    #[cfg(any(test, test_support))]
    pub fn address(&self) -> SocketAddr {
        self.shared.address
    }

    /// How many connections are being served, how many handles of the door's state they hold (the door's own and the listener's are not
    /// counted: so this one is exact only while the listener runs, and one short once the door is shut) and how many calls are listed as
    /// being worked on: a test reads the three after a hostile connection to see that nothing of it is left running or kept.
    #[cfg(any(test, test_support))]
    pub fn serving(&self) -> (usize, usize, usize) {
        (
            self.shared.live.load(Ordering::SeqCst),
            Arc::strong_count(&self.shared).saturating_sub(2),
            locked(&self.shared.working).len(),
        )
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.shared.close();
    }
}

/// Opens a door for a Thread, with the tools of `cursio mcp` as this program runs them, and with the tool of a window that the person may lend to the Thread's agent (`mcp::window`) put to `window`: the door
/// lists it while a window is lent to the Thread that it is the door of, and never at another time. None gives the tools alone. The failure is a clause for after a colon in the footer's card (`io_words`:
/// lower case, no full stop, never the system's own text with its number).
pub fn open_lent(wish: Wish, window: Option<Arc<dyn Lent>>) -> Result<Door, String> {
    let exe = own_program().map_err(|error| crate::io_words::cannot("find", "its own program file", &error))?;
    open_with_window(wish, Box::new(Spawner::of(&exe)), Limits::default(), window)
}

/// `open_lent` for a Thread that is lent no window: where the tests of the door begin.
#[cfg(any(test, test_support))]
pub fn open(wish: Wish) -> Result<Door, String> {
    open_lent(wish, None)
}

/// Where this program is, which is what runs a tool.
fn own_program() -> std::io::Result<std::path::PathBuf> {
    #[cfg(any(test, test_support))]
    if is_refused(Refusal::Program) {
        return Err(std::io::Error::from(std::io::ErrorKind::NotFound));
    }
    std::env::current_exe()
}

/// The key that a door asks of whoever knocks: `None` where the system gives no random numbers.
fn make_key() -> Option<Key> {
    #[cfg(any(test, test_support))]
    if is_refused(Refusal::RandomNumbers) {
        return None;
    }
    Key::make()
}

/// A listener on the loopback address and a port of the system's pick.
fn listen_on_loopback() -> std::io::Result<TcpListener> {
    #[cfg(any(test, test_support))]
    if is_refused(Refusal::Port) {
        return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    }
    // Loopback only: never `0.0.0.0` and never `::`, whatever the computer is connected to. The port is the system's pick.
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
}

/// The same with a runner of the caller's and bounds of its own, for a Thread that is lent no window.
#[cfg(any(test, test_support))]
pub fn open_with(wish: Wish, runner: Box<dyn Runner>, limits: Limits) -> Result<Door, String> {
    open_with_window(wish, runner, limits, None)
}

/// The same, with the tool of a lent window put to `window`.
pub fn open_with_window(wish: Wish, runner: Box<dyn Runner>, limits: Limits, window: Option<Arc<dyn Lent>>) -> Result<Door, String> {
    let options = Options::parse(&wish.args)?;
    let server = Server::new(&options, runner).in_pane(wish.pane).with_asker(wish.asker).with_hold(Some(limits.hold));
    open_server(server, limits, window)
}

pub(super) fn open_server(server: Server, limits: Limits, window: Option<Arc<dyn Lent>>) -> Result<Door, String> {
    let key = make_key().ok_or(NO_RANDOM_NUMBERS)?;
    let listener = listen_on_loopback().map_err(|error| crate::io_words::why(&error))?;
    let address = listener.local_addr().map_err(|error| crate::io_words::why(&error))?;
    let closed = Arc::new(AtomicBool::new(false));
    // The window's process knows the Thread by its pane and not by its session, so a connection that this door took and that speaks after the door was shut, and after the window was lent to the
    // Thread's next session, would be given what was lent to that one: the door asks for the window only while it is open (`mcp::window::held_until`).
    let events_id = if window.is_some() || server.watches_assistant() {
        let mut bytes = [0u8; 16];
        crate::os_fs::random_bytes(&mut bytes).ok_or(NO_RANDOM_NUMBERS)?;
        Some(u128::from_be_bytes(bytes).to_string())
    } else { None };
    let window = window.map(|window| held_until(Arc::clone(&closed), window));
    // What `initialize` says of `tools.listChanged` is so here: a client that opens the stream of events (`stream_notices`) is told when the list changes, and one that does not asks for the list again.
    let server = server.with_window(window);
    let shared = Arc::new(Shared {
        events_id,
        wake_catalog: Mutex::new(None),
        catalog_changed: AtomicBool::new(false),
        assistant_notice: Mutex::new(None),
        server,
        address,
        access: Access::new(key, address.port()),
        limits,
        closed,
        live: AtomicUsize::new(0),
        streams: AtomicUsize::new(0),
        working: Mutex::new(HashMap::new()),
    });
    let listening = Arc::clone(&shared);
    std::thread::Builder::new()
        .name("mcp-http".to_string())
        .spawn(move || listen(&listener, &listening))
        .map_err(|error| crate::io_words::why(&error))?;
    Ok(Door { shared })
}

/// A connection's place among the `most_live`, given back when this is dropped.
struct Place<'a>(&'a Shared);

impl Drop for Place<'_> {
    fn drop(&mut self) {
        self.0.live.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A call that is being worked on, listed by its id until this is dropped.
struct Listed<'a> {
    shared: &'a Shared,
    id: String,
    cancel: Cancel,
}

impl Drop for Listed<'_> {
    fn drop(&mut self) {
        let mut working = locked(&self.shared.working);
        // Only our own entry: a second call with the same id may have taken the first one's place in the list.
        if working.get(&self.id).is_some_and(|ours| Arc::ptr_eq(ours, &self.cancel)) {
            working.remove(&self.id);
        }
    }
}

/// Takes the connections that knock, until the door is shut.
fn listen(listener: &TcpListener, shared: &Arc<Shared>) {
    for knock in listener.incoming() {
        if shared.is_closed() {
            return;
        }
        let Ok(mut stream) = knock else {
            // Out of descriptors, say: not a reason to spin.
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        if shared.live.fetch_add(1, Ordering::SeqCst) >= shared.limits.most_live {
            shared.live.fetch_sub(1, Ordering::SeqCst);
            // Turned away without waiting: `respond` lingers for a client that is still sending, and a client that says nothing and does not
            // close would hold this thread, which takes every connection, for a second each. A stream that does not block lets `respond` take
            // what has already come, and let go.
            let _ = stream.set_nonblocking(true);
            wire::respond(&mut stream, 503, None, &[], b"");
            continue;
        }
        let serving = Arc::clone(shared);
        let spawned = std::thread::Builder::new().name("mcp-http-connection".to_string()).spawn(move || {
            // The place is given back however the connection ends: a tool that panics ends it too, and a place that was kept would be lost for
            // good (a door with `most_live` of them lost answers 503 to everything).
            let _place = Place(&serving);
            serve(stream, &serving);
        });
        if spawned.is_err() {
            shared.live.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

/// What a request is answered with when it was not read.
fn say_refused(stream: &mut TcpStream, refused: &Refused) {
    let status = match refused {
        Refused::Slow => 408,
        Refused::TooBig => 413,
        Refused::HeadTooBig => 431,
        Refused::Bad(_) => 400,
        Refused::Gone => return,
    };
    wire::respond(stream, status, None, &[], b"");
}

/// One connection: who knocks is asked before anything that they ask is read, and the body is read only for one that may.
fn serve(mut stream: TcpStream, shared: &Shared) {
    let _ = stream.set_nodelay(true);
    let deadline = Instant::now() + shared.limits.read_within;
    let incoming = match wire::read_head(&mut stream, deadline) {
        Ok(incoming) => incoming,
        Err(refused) => return say_refused(&mut stream, &refused),
    };
    // The three questions come first and tell nothing: a request that fails one is answered with its status and with nothing else, and
    // neither its path, its method nor the size of its body is looked at.
    match shared.access.judge(&incoming.head) {
        Verdict::Let => {}
        Verdict::Forbidden => return wire::respond(&mut stream, 403, None, &[], b""),
        Verdict::Unauthorized => return wire::respond(&mut stream, 401, None, &[("WWW-Authenticate", "Bearer")], b""),
    }
    if let Some(id) = &shared.events_id {
        match incoming.head.header("mcp-session-id") {
            Has::No => {}
            Has::One(value) if value == id => {}
            _ => return wire::respond(&mut stream, 404, None, &[], b""),
        }
    }
    if incoming.head.target != PATH {
        return wire::respond(&mut stream, 404, None, &[], b"");
    }
    // The tools are asked for by POST. A GET that asks for events opens the one stream that the door speaks on by itself (`stream_notices`); any other GET, and any other method, is the
    // protocol's answer for a server that takes no more: 405, with what it does take.
    if incoming.head.method == "GET" && asks_for_stream(&incoming.head) {
        return stream_notices(&mut stream, shared);
    }
    if incoming.head.method != "POST" {
        return wire::respond(&mut stream, 405, None, &[("Allow", "GET, POST")], b"");
    }
    let body = match incoming.body(shared.limits.most_body) {
        Ok(body) => body,
        Err(refused) => return say_refused(&mut stream, &refused),
    };
    let message: Value = match serde_json::from_slice(&body) {
        Ok(message) => message,
        Err(_) => {
            let said = json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "not JSON"}});
            return wire::respond(&mut stream, 400, Some("application/json"), &[], said.to_string().as_bytes());
        }
    };
    // A door that was shut is the door of a session that is over. What a connection that it took before it was shut says now is not answered, and no tool of it is run: by now the window that the
    // call would ask for may be lent to the Thread's next session.
    if shared.is_closed() {
        return wire::respond(&mut stream, 503, None, &[], b"");
    }
    // Even simultaneous requests with the same JSON-RPC id have distinct responses.
    let receipt = Mutex::new(None);
    match answers(shared, &stream, &message, &receipt) {
        Some(answer) => {
            let session = shared.events_id.as_deref().filter(|_| message["method"] == "initialize" && answer.get("result").is_some());
            let header = session.map(|id| ("Mcp-Session-Id", id));
            wire::respond_then(&mut stream, 200, Some("application/json"), header.as_slice(), answer.to_string().as_bytes(), |written| {
                shared.server.settle_receipt(&receipt, written && !shared.is_closed());
            })
        }
        // What was only told to the server, or answered an answer of its own: accepted, with nothing to say.
        None => wire::respond(&mut stream, 202, None, &[], b""),
    }
}

/// Whether a request asks for a stream of events: it has one `Accept` that lists `text/event-stream` (as the protocol makes a client's GET for the stream do), and not with a weight of nothing. `*/*`
/// does not ask for one: a program that takes anything (a `curl`) is not made to wait on a stream.
fn asks_for_stream(head: &Head) -> bool {
    let Has::One(accept) = head.header("accept") else { return false };
    accept.split(',').any(|range| {
        let mut parts = range.split(';');
        let kind = parts.next().unwrap_or_default().trim();
        let nothing = parts.any(|parameter| parameter.trim().strip_prefix("q=").is_some_and(|weight| weight.trim().parse::<f32>().is_ok_and(|weight| weight <= 0.0)));
        kind.eq_ignore_ascii_case("text/event-stream") && !nothing
    })
}

/// A stream's place among the `MOST_STREAMS`, given back when this is dropped.
struct Kept<'a>(&'a Shared);

impl<'a> Kept<'a> {
    /// A place, or none where `MOST_STREAMS` are open.
    fn take(shared: &'a Shared) -> Option<Kept<'a>> {
        if shared.streams.fetch_add(1, Ordering::SeqCst) >= MOST_STREAMS {
            shared.streams.fetch_sub(1, Ordering::SeqCst);
            return None;
        }
        Some(Kept(shared))
    }
}

impl Drop for Kept<'_> {
    fn drop(&mut self) {
        self.0.streams.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The stream of events that a client opens with a GET, for as long as the door is open and the client reads it. The door says on it, and nothing else, that the list of tools changed: the tool of a window
/// is listed while one is lent to the Thread, so a person's Go, and the person's Stop, change what a client that listed the tools earlier has, and the client is told to ask again. What it is told carries
/// no tool and no word of the window, and a call that it then makes is asked of the window as any call is (the lease that it is lent under, and the door that must still be open): a stream gives no right.
/// A door that is shut ends its streams, and says nothing on them after, so a client of a session that is over is told nothing of the next session's grant. A client that hangs up is found out within
/// `LOOK_EVERY`, and its place is given back.
fn stream_notices(stream: &mut TcpStream, shared: &Shared) {
    // A door that was shut is the door of a session that is over (see `serve`).
    if shared.is_closed() {
        return wire::respond(stream, 503, None, &[], b"");
    }
    let Some(_kept) = Kept::take(shared) else {
        return wire::respond(stream, 503, None, &[("Retry-After", "5")], b"");
    };
    if !wire::open_stream(stream) {
        return;
    }
    let mut watch = shared.server.watch_window();
    let mut assistant = Default::default();
    let mut wake = false;
    let (mut looked, mut said) = (Instant::now(), Instant::now());
    loop {
        std::thread::sleep(LOOK_EVERY);
        if shared.is_closed() || gone(stream) {
            break;
        }
        // Yield one read interval after the flush: the client records the revision when it receives the event.
        // This is only a request to consult its catalog. Readiness still requires a written list for the current lease.
        if wake {
            wake = false;
            if let Some(notify) = locked(&shared.wake_catalog).as_ref()
                && !shared.catalog_changed.swap(true, Ordering::AcqRel)
            {
                notify();
            }
        }
        if looked.elapsed() >= shared.limits.watch_every {
            looked = Instant::now();
            // The window is asked of only while the door is open, and what it says is told only if the door is still open when it is said.
            // A relist covers both tools. Do not delay a lease change for
            // another IPC round trip, or query a closed Thread after a wait.
            let window_changed = shared.server.window_moved(&mut watch);
            if (window_changed || (!shared.is_closed() && shared.server.assistant_changed(&mut assistant))) && !shared.is_closed() {
                if !window_changed {
                    *locked(&shared.assistant_notice) = assistant.offered();
                }
                if !wire::event(stream, LIST_CHANGED) {
                    break;
                }
                wake = true;
                said = Instant::now();
            }
        }
        if said.elapsed() >= KEEP_ALIVE {
            if !wire::comment(stream, "keep-alive") {
                break;
            }
            said = Instant::now();
        }
    }
    wire::end_stream(stream);
}

/// The answer to a message, or to each of a batch of them; none when there is nothing to answer.
fn answers(shared: &Shared, stream: &TcpStream, message: &Value, receipt: &Mutex<Option<String>>) -> Option<Value> {
    match message {
        Value::Array(batch) if !batch.is_empty() => {
            let said: Vec<Value> = batch.iter().filter_map(|one| answer(shared, stream, one, receipt)).collect();
            (!said.is_empty()).then_some(Value::Array(said))
        }
        Value::Array(_) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32600, "message": "not a request"}})),
        one => answer(shared, stream, one, receipt),
    }
}

/// The answer to one message. A request is worked on while the connection is looked at: a client that goes away, and a door that is
/// shut, take back what is being done for it.
fn answer(shared: &Shared, stream: &TcpStream, message: &Value, receipt: &Mutex<Option<String>>) -> Option<Value> {
    let method = message.get("method").and_then(Value::as_str);
    let id = message.get("id").filter(|id| !id.is_null());
    let Some(id) = id.filter(|_| method.is_some()) else {
        // What the server is told and not asked, and what answers the server: the one that the client takes back is the one it names.
        if method == Some("notifications/cancelled")
            && let Some(wanted) = message.pointer("/params/requestId")
        {
            shared.take_back(wanted);
        }
        return shared.server.answer(message, &Cancel::default());
    };
    let cancel = Cancel::default();
    locked(&shared.working).insert(id.to_string(), Arc::clone(&cancel));
    // Off the list however the work ends: a tool that panics must not leave its call listed.
    let _listed = Listed { shared, id: id.to_string(), cancel: Arc::clone(&cancel) };
    if shared.is_closed() {
        cancel.store(true, Ordering::SeqCst);
    }
    std::thread::scope(|scope| {
        let (done, wait) = mpsc::channel();
        let (server, taken_back) = (&shared.server, &cancel);
        scope.spawn(move || {
            let _ = done.send(server.answer_with_receipt(message, taken_back, receipt));
        });
        loop {
            match wait.recv_timeout(LOOK_EVERY) {
                Ok(said) => break said,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if shared.is_closed() || gone(stream) {
                        cancel.store(true, Ordering::SeqCst);
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break None,
            }
        }
    })
}

/// Whether the client has hung up: its end of the connection says it will send no more (nothing is read from it here).
fn gone(stream: &TcpStream) -> bool {
    if stream.set_nonblocking(true).is_err() {
        return true;
    }
    let mut one = [0_u8; 1];
    let hung_up = match stream.peek(&mut one) {
        Ok(0) => true,
        Ok(_) => false,
        Err(error) => !matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted),
    };
    let _ = stream.set_nonblocking(false);
    hung_up
}
