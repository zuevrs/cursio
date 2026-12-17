//! The record of failed requests (`capture`) against the REAL web view of the system and a server of this computer itself (nothing else is reached): the script that the window puts into a page
//! (`put_record`) stands in the page's own world, sees the requests that the page's own scripts make with `fetch` and `XMLHttpRequest`, tells the window of them through its handler, and what the
//! window then keeps is the failed ones with their addresses made small. The web view's profile is its non-persistent store, so nothing of the run is kept on disk, and the window is a plain one
//! that nobody sees.
//!
//! What must hold: the script says that it is in place; a request that fails (a page that is not there, a server error, a redirect that ends in a page that is not there, a request of
//! `XMLHttpRequest`, one to a port that nobody listens on) is a row with its method and its address with no query, no fragment and no credentials, and the request that went well is counted
//! and is no row; nothing that the page sent (a header's value, a query's value) is in any message; the record is in the page that comes next in the tab; and a page that was let go of says
//! nothing more.
//!
//! It does nothing unless `CURSIO_REAL_VIEW` is set, because it needs the system's web view and a window server (see `challenge_real_tests`, the same way: this very program is started again with
//! `MAIN` in its environment and a function that the system runs before `main` does the checks on the main thread). Run it on a Mac, alone:
//! `CURSIO_REAL_VIEW=1 cargo test --locked --release --features offscreen record_real_tests -- --nocapture`.
use super::*;
use crate::browser::native::capture::{self, Capture, Outcome, Seen, Why};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

/// The page that makes requests when it is told to, and nothing else: `run` is called by the test, with the port that nobody listens on.
const PAGE: &str = r#"<!doctype html><meta charset=utf-8><title>fixture</title>
<script>
function run(closed) {
  fetch("/ok");
  fetch("/missing?token=SECRET#frag");
  fetch("/boom", { method: "POST", headers: { Authorization: "Bearer SECRET" } });
  fetch("/old");
  var x = new XMLHttpRequest();
  x.open("GET", "/unavailable?k=SECRET");
  x.send();
  fetch("http://127.0.0.1:" + closed + "/refused").catch(function () {});
}
</script>
<p>a page that makes requests when it is told to</p>"#;

/// A server on this computer that answers the page and a few addresses with the answers that a record has to tell apart. It hears nothing but what comes to its own port, on the loopback address.
struct Site {
    port: u16,
    stop: Arc<AtomicBool>,
}

impl Site {
    fn start() -> Site {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a server on this computer");
        let port = listener.local_addr().expect("its address").port();
        listener.set_nonblocking(true).expect("a server that does not wait");
        let stop = Arc::new(AtomicBool::new(false));
        let ended = stop.clone();
        std::thread::spawn(move || {
            while !ended.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        std::thread::spawn(move || answer(stream));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(10)),
                }
            }
        });
        Site { port, stop }
    }

    fn address(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// One request of a connection: read, and answered as the page's site would.
fn answer(mut stream: TcpStream) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let mut request = Vec::new();
    let mut chunk = [0_u8; 1024];
    while !request.windows(4).any(|window| window == b"\r\n\r\n") {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(count) => request.extend_from_slice(&chunk[..count]),
        }
        if request.len() > 16_384 {
            return;
        }
    }
    let text = String::from_utf8_lossy(&request).into_owned();
    let target = text.lines().next().unwrap_or_default().split_whitespace().nth(1).unwrap_or("/").to_string();
    let path = target.split(['?', '#']).next().unwrap_or("/");
    let (status, extra, body) = match path {
        "/" | "/second" => ("200 OK", String::new(), PAGE),
        "/ok" => ("200 OK", String::new(), "ok"),
        "/boom" => ("500 Internal Server Error", String::new(), "boom"),
        "/unavailable" => ("503 Service Unavailable", String::new(), "unavailable"),
        "/old" => ("302 Found", "Location: /gone\r\n".to_string(), ""),
        _ => ("404 Not Found", String::new(), "missing"),
    };
    let response = format!("HTTP/1.1 {status}\r\n{extra}Content-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

/// Lets the main thread's run loop serve the callbacks of the web view for `seconds`.
fn pump(seconds: f64) {
    // SAFETY: `NSRunLoop` and `NSDate` are Foundation's own; the run loop of the main thread is what serves the callbacks of a web view.
    unsafe {
        let run_loop: Retained<AnyObject> = msg_send![class(c"NSRunLoop").expect("NSRunLoop"), currentRunLoop];
        let mode = ns("kCFRunLoopDefaultMode");
        let until: Retained<AnyObject> = msg_send![class(c"NSDate").expect("NSDate"), dateWithTimeIntervalSinceNow: seconds];
        let _: Bool = msg_send![&*run_loop, runMode: &*mode, beforeDate: &*until];
    }
    std::thread::sleep(Duration::from_millis(2));
}

/// Waits, serving the run loop, until `done` says so, and no longer than `limit` (stretched on a busy machine).
fn wait_for(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let limit = crate::testkit::slack_for(limit);
    let began = Instant::now();
    loop {
        if done() {
            return true;
        }
        if began.elapsed() > limit {
            return false;
        }
        pump(0.02);
    }
}

/// Serves the run loop for `seconds` and says whether `quiet` held all the time.
fn stays(seconds: f64, mut quiet: impl FnMut() -> bool) -> bool {
    let began = Instant::now();
    while began.elapsed().as_secs_f64() < seconds {
        if !quiet() {
            return false;
        }
        pump(0.02);
    }
    true
}

/// Brings in the system's WebKit, which only the build that shows native pages links (this program is not that build, and the delegate is asked for by the runtime).
fn load_web_kit() {
    // SAFETY: `NSBundle`'s own messages, with a path and no other argument.
    let loaded: Bool = unsafe {
        let bundle: Option<Retained<AnyObject>> = msg_send![class(c"NSBundle").expect("NSBundle"), bundleWithPath: &*ns("/System/Library/Frameworks/WebKit.framework")];
        match bundle {
            Some(bundle) => msg_send![&*bundle, load],
            None => Bool::NO,
        }
    };
    assert!(loaded.as_bool(), "the system's WebKit was loaded");
}

/// A window that nobody sees, with a web view in it that has the delegate of a page of the Browser and a profile that keeps nothing.
struct Room {
    _window: Retained<AnyObject>,
    web: Retained<AnyObject>,
    wire: Retained<Wire>,
    events: Arc<Events>,
}

impl Room {
    fn new() -> Room {
        let (wake, _heard) = futures::channel::mpsc::unbounded::<()>();
        let events = Events::new(wake);
        let wire = Wire::new(events.clone(), 1);
        // SAFETY: plain AppKit and WebKit messages, to classes found by name, with the arguments their headers say, on the main thread; the window is kept by the room as long as the web view is used.
        let (window, web) = unsafe {
            let store: Retained<AnyObject> = msg_send![class(c"WKWebsiteDataStore").expect("WKWebsiteDataStore"), nonPersistentDataStore];
            let app: Retained<AnyObject> = msg_send![class(c"NSApplication").expect("NSApplication"), sharedApplication];
            // `NSApplicationActivationPolicyAccessory`: no icon in the Dock and no menu bar for the test, and a window may stand.
            let _: Bool = msg_send![&*app, setActivationPolicy: 1isize];
            let rect = NSRect::new(NSPoint::new(60.0, 60.0), NSSize::new(640.0, 360.0));
            let allocated: Allocated<AnyObject> = msg_send![class(c"NSWindow").expect("NSWindow"), alloc];
            let window: Retained<AnyObject> = msg_send![allocated, initWithContentRect: rect, styleMask: 1usize, backing: 2usize, defer: Bool::NO];
            let _: () = msg_send![&*window, setReleasedWhenClosed: Bool::NO];
            let content: Option<Retained<AnyObject>> = msg_send![&*window, contentView];
            let content = content.expect("a window has a content view");
            let configuration: Retained<AnyObject> = msg_send![class(c"WKWebViewConfiguration").expect("WKWebViewConfiguration"), new];
            let _: () = msg_send![&*configuration, setWebsiteDataStore: &*store];
            let allocated: Allocated<AnyObject> = msg_send![class(c"WKWebView").expect("WKWebView"), alloc];
            let web: Retained<AnyObject> = msg_send![allocated, initWithFrame: rect, configuration: &*configuration];
            let _: () = msg_send![&*web, setNavigationDelegate: &*wire];
            let _: () = msg_send![&*web, setUIDelegate: &*wire];
            let _: () = msg_send![&*content, addSubview: &*web];
            // Behind every other window: it is shown, and no one's work is in the way.
            let _: () = msg_send![&*window, orderBack: None::<&AnyObject>];
            (window, web)
        };
        Room { _window: window, web, wire, events }
    }

    /// Takes the page to `address`.
    fn load(&self, address: &str) {
        // SAFETY: `URLWithString:`, `requestWithURL:` and `loadRequest:` are Foundation's and WebKit's own, given a string, a URL and a request.
        unsafe {
            let url: Option<Retained<AnyObject>> = msg_send![class(c"NSURL").expect("NSURL"), URLWithString: &*ns(address)];
            let url = url.expect("an address");
            let request: Retained<AnyObject> = msg_send![class(c"NSURLRequest").expect("NSURLRequest"), requestWithURL: &*url];
            let _: Option<Retained<AnyObject>> = msg_send![&*self.web, loadRequest: &*request];
        }
    }

    fn title(&self) -> String {
        // SAFETY: `title` is the web view's own and answers a string or nothing.
        let title: Option<Retained<AnyObject>> = unsafe { msg_send![&*self.web, title] };
        title.as_deref().map(text_of).unwrap_or_default()
    }

    fn loading(&self) -> bool {
        // SAFETY: `isLoading` is the web view's own.
        let loading: Bool = unsafe { msg_send![&*self.web, isLoading] };
        loading.as_bool()
    }

    /// Runs `source` in the page's own world, as a script of the page would (what it answers is not wanted).
    fn run(&self, source: &str) {
        let world = page_world().expect("the page's own world");
        // SAFETY: `evaluateJavaScript:inFrame:inContentWorld:completionHandler:` is the web view's own, given a string, the main frame, the page's world and no handler.
        unsafe {
            let _: () = msg_send![&*self.web, evaluateJavaScript: &*ns(source), inFrame: None::<&AnyObject>, inContentWorld: &*world, completionHandler: None::<&DynBlock<dyn Fn(*mut AnyObject, *mut AnyObject)>>];
        }
    }

    /// What the record's script said since the last look.
    fn said(&self) -> Vec<String> {
        self.events.take().into_iter().filter_map(|event| if let Event::Script { json, .. } = event { Some(json) } else { None }).collect()
    }
}

/// Whether a message of the page is the script's word that it is in place.
fn is_hello(json: &str, nonce: &str) -> bool {
    capture::decode(json, nonce).is_some_and(|seen| matches!(seen, Seen::Hello))
}

fn a_record_sees_what_the_pages_own_scripts_ask_for_and_keeps_only_what_failed_made_small() {
    let site = Site::start();
    // A port that nobody listens on: it was free a moment ago and is let go of.
    let closed = TcpListener::bind("127.0.0.1:0").expect("a port").local_addr().expect("its address").port();
    let room = Room::new();
    let nonce = "cp-00000000000000ab";

    // The page is there before the record is asked for, as it is when a person looks at a page and then asks.
    room.load(&site.address("/"));
    assert!(wait_for(Duration::from_secs(30), || !room.loading() && room.title() == "fixture"), "the fixture page loaded (its title is {:?})", room.title());
    room.said();
    let script = capture::shim(nonce);
    assert!(put_record(&room.web, &room.wire, Some(&script)), "the record was put into the page");
    let mut heard: Vec<String> = Vec::new();
    assert!(
        wait_for(Duration::from_secs(20), || {
            heard.extend(room.said());
            heard.iter().any(|json| is_hello(json, nonce))
        }),
        "the record in the page said that it was there: {heard:?}"
    );

    // The page makes its requests; each message goes through the model as the window feeds it.
    room.run(&format!("run({closed})"));
    let mut record = Capture::new(nonce.to_string());
    let (mut fed, mut clock) = (0, 0_u64);
    let ended = wait_for(Duration::from_secs(30), || {
        heard.extend(room.said());
        while fed < heard.len() {
            if let Some(seen) = capture::decode(&heard[fed], nonce) {
                clock += 10;
                let _ = record.observe(clock, seen);
            }
            fed += 1;
        }
        record.seen() >= 6 && record.unfinished() == 0
    });
    assert!(ended, "the six requests of the page were seen and ended: seen {}, not ended {}, said {heard:?}", record.seen(), record.unfinished());
    assert_eq!(record.seen(), 6, "every request of the page's scripts is counted, the one that went well too");
    let row = |method: &str, path: &str| record.rows().iter().find(|row| row.method == method && row.address.ends_with(path)).cloned();
    assert_eq!(row("GET", "/missing").map(|row| row.outcome), Some(Outcome::Status(404)), "rows: {:?}", record.rows());
    assert_eq!(row("POST", "/boom").map(|row| row.outcome), Some(Outcome::Status(500)));
    assert_eq!(row("GET", "/unavailable").map(|row| row.outcome), Some(Outcome::Status(503)), "a request of XMLHttpRequest is a row too");
    let old = row("GET", "/old").expect("the redirect that ended in a page that is not there is a row");
    assert_eq!(old.outcome, Outcome::Status(404));
    assert!(old.to.as_deref().is_some_and(|to| to.ends_with("/gone")), "it says where it ended: {old:?}");
    assert_eq!(row("GET", "/refused").map(|row| row.outcome), Some(Outcome::Failed(Why::Network)), "a port that nobody listens on is no answer");
    assert!(row("GET", "/ok").is_none(), "a request that went well is no row");
    assert_eq!(record.rows().len(), 5, "rows: {:?}", record.rows());
    assert!(record.rows().iter().all(|row| row.address.starts_with("http://127.0.0.1:")), "the address is the place and the path");
    let everything = heard.join("\n");
    for private in ["SECRET", "token", "frag", "Bearer", "Authorization", "k="] {
        assert!(!everything.contains(private), "{private} left the page in a message: {everything}");
    }
    println!("the record: six requests seen, five rows, nothing of a query, fragment or header said");

    // The page that comes next in the tab has the record in it from its first line.
    let before = heard.len();
    room.load(&site.address("/second"));
    assert!(
        wait_for(Duration::from_secs(30), || {
            heard.extend(room.said());
            heard[before..].iter().any(|json| is_hello(json, nonce))
        }),
        "the record was in the next page of the tab: {:?}",
        &heard[before..]
    );
    println!("the record: in the next page of the tab");

    // Taken out, the page says nothing more, in this document and in the next.
    assert!(put_record(&room.web, &room.wire, None), "the record was taken out of the page");
    room.said();
    room.run(&format!("run({closed})"));
    assert!(stays(2.0, || room.said().is_empty()), "a page that the record was taken out of said something");
    room.load(&site.address("/"));
    assert!(wait_for(Duration::from_secs(30), || !room.loading() && room.title() == "fixture"));
    room.run(&format!("run({closed})"));
    assert!(stays(2.0, || room.said().is_empty()), "the next page of a tab that the record was taken out of said something");
    println!("the record: taken out, and nothing more is said in this page or the next");
}

/// What tells this program, started again by the test below, to do the checks on its main thread instead of running the tests.
const MAIN: &str = "CURSIO_REAL_RECORD_CHECKS";

/// The checks, in the order that they are told.
fn checks() {
    load_web_kit();
    a_record_sees_what_the_pages_own_scripts_ask_for_and_keeps_only_what_failed_made_small();
}

// The system runs this before `main`, on the main thread, as it does each initializer of a program. Only a program that was started for it (`MAIN` is in its environment) does anything.
#[used]
#[unsafe(link_section = "__DATA,__mod_init_func")]
static BEFORE_MAIN: extern "C" fn() = before_main;

extern "C" fn before_main() {
    if std::env::var_os(MAIN).is_none() {
        return;
    }
    let verdict = std::panic::catch_unwind(checks);
    if let Err(panic) = &verdict {
        let words = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|words| (*words).to_string())).unwrap_or_default();
        println!("FAILED: {words}");
    }
    std::process::exit(if verdict.is_ok() { 0 } else { 1 });
}

/// What a person sets to have the test do its work.
const ASKED: &str = "CURSIO_REAL_VIEW";

#[test]
fn a_record_in_a_real_page_sees_its_own_scripts_requests_and_goes_when_taken_out() {
    if std::env::var_os(ASKED).is_none() {
        println!("SKIPPED: {ASKED} is not set, so no real web view was opened and nothing was checked");
        return;
    }
    let program = std::env::current_exe().expect("the path of this program");
    let said = std::env::temp_dir().join(format!("cursio-real-record-checks-{}.txt", std::process::id()));
    let file = std::fs::File::create(&said).expect("a file for what the checks say");
    let mut child = Command::new(program)
        .env(MAIN, "1")
        .env("CURSIO_CONFIG", "/nonexistent")
        .stdin(Stdio::null())
        .stdout(file.try_clone().expect("the file twice"))
        .stderr(file)
        .spawn()
        .expect("this program again");
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("the end of the checks") {
            break Some(status);
        }
        if started.elapsed() > crate::testkit::slack_for(Duration::from_secs(240)) {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let words = std::fs::read_to_string(&said).unwrap_or_default();
    std::fs::remove_file(&said).ok();
    println!("{words}");
    assert!(status.is_some(), "the checks did not end in 240 seconds: {words}");
    assert!(status.is_some_and(|status| status.success()), "the checks failed: {words}");
}
