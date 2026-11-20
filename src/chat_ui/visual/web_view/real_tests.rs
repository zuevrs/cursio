//! The host of the visuals against the REAL web view of the system, which a window test cannot make (it makes a stand-in): the pages that a hostile visual would be are given to views
//! made by `Views::make`, in a window of their own that nobody sees, and a server on this computer writes down every connection that reaches it. What must hold: each page is shown, or
//! refused and counted, as it should be; the server hears nothing, not even a bare connection; a page that never ends does not hold up the window; and a view that is let go of goes.
//!
//! It does nothing unless `CURSIO_REAL_VIEW` is set, because it needs the system's web view and a window server, and it takes some seconds. It is no `#[ignore]`: the Windows lint
//! counts the ignored tests and never lets that count grow, and a test that does nothing without its variable costs a gate nothing (the gate drops every `CURSIO_*` of its shell).
//! Run it on a Mac, alone and with nobody's window in the way:
//! `CURSIO_REAL_VIEW=1 cargo test --locked --release --features offscreen web_view::real_tests -- --nocapture`. The container of a view is a plain `NSView` here, since the
//! window's composition is the Browser's and a test cannot make it, so what is proved is the view and its wall, not its place in a GPUI window.
//!
//! A web view is made and served on the MAIN thread, and the test harness gives a test a thread of its own (also with one test thread). So the test starts this very program again with
//! `MAIN` in its environment, and a function that the system runs before `main`, on the main thread, does the checks there and ends the process with their verdict; the test only reads it.

use super::*;
use crate::chat_ui::mermaid;
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn colors() -> mermaid::Colors {
    mermaid::Colors {
        text: "#d4d4d4".into(),
        dim: "#9a9a9a".into(),
        line: "#707070".into(),
        fill: "#2a2a2a".into(),
        stroke: "#5a8fd8".into(),
        ground: "#1e1e1e".into(),
        frame: "#232a35".into(),
    }
}

fn class(name: &CStr) -> &'static AnyClass {
    class_named(name).expect("a system class")
}

/// What a person's page does, one thing each; the address is the server of the test, which must never hear of it.
const PAGES: [(&str, &str); 7] = [
    ("chart", "<div style=\"height:123px;background:#4a90d9\"></div>"),
    ("fetch", "<p>x</p><script>fetch('http://127.0.0.1:@PORT@/fetch').catch(function(){});</script>"),
    ("image", "<img src=\"http://127.0.0.1:@PORT@/pixel.png\"><p>x</p>"),
    ("link", "<a id=\"a\" href=\"http://127.0.0.1:@PORT@/link\">go</a><script>document.getElementById('a').click();</script>"),
    ("window", "<p>x</p><script>window.open('http://127.0.0.1:@PORT@/window');</script>"),
    ("form", "<form id=\"f\" method=\"post\" action=\"http://127.0.0.1:@PORT@/form\"><input name=\"a\" value=\"1\"></form><script>document.getElementById('f').submit();</script>"),
    (
        "hint",
        "<link rel=\"preconnect\" href=\"http://127.0.0.1:@PORT@/\"><link rel=\"dns-prefetch\" href=\"http://127.0.0.1:@PORT@/\"><link rel=\"prefetch\" href=\"http://127.0.0.1:@PORT@/p\"><p>x</p>",
    ),
];

/// Lets the main thread's run loop serve the callbacks of the web views for `seconds`.
fn pump(seconds: f64) {
    // SAFETY: `NSRunLoop` and `NSDate` are Foundation's own; the run loop of the main thread is what serves the callbacks of a web view.
    unsafe {
        let run_loop: Retained<AnyObject> = msg_send![class(c"NSRunLoop"), currentRunLoop];
        let mode = ns("kCFRunLoopDefaultMode");
        let until: Retained<AnyObject> = msg_send![class(c"NSDate"), dateWithTimeIntervalSinceNow: seconds];
        let _: Bool = msg_send![&*run_loop, runMode: &*mode, beforeDate: &*until];
    }
    std::thread::sleep(Duration::from_millis(2));
}

/// The window nobody sees (the system slows down a view that has none) and the container that stands in it.
fn window_with_container() -> (Retained<AnyObject>, Retained<AnyObject>) {
    // SAFETY: plain AppKit messages with the arguments their headers say, on the main thread; the window is kept by the caller as long as the container is used.
    unsafe {
        let app: Retained<AnyObject> = msg_send![class(c"NSApplication"), sharedApplication];
        // `NSApplicationActivationPolicyProhibited`: no icon and no menu bar for the test.
        let _: Bool = msg_send![&*app, setActivationPolicy: 2isize];
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(640.0, 360.0));
        let allocated: Allocated<AnyObject> = msg_send![class(c"NSWindow"), alloc];
        // A window with no frame, buffered, and drawn at once.
        let window: Retained<AnyObject> = msg_send![allocated, initWithContentRect: rect, styleMask: 0usize, backing: 2usize, defer: Bool::NO];
        let allocated: Allocated<AnyObject> = msg_send![class(c"NSView"), alloc];
        let content: Retained<AnyObject> = msg_send![allocated, initWithFrame: rect];
        let _: () = msg_send![&*window, setContentView: &*content];
        let allocated: Allocated<AnyObject> = msg_send![class(c"NSView"), alloc];
        let container: Retained<AnyObject> = msg_send![allocated, initWithFrame: rect];
        let _: () = msg_send![&*content, addSubview: &*container];
        let _: () = msg_send![&*window, orderBack: None::<&AnyObject>];
        (window, container)
    }
}

/// The views of the test, made by hand: what `Views::new` does, with a container of the test's own where the window's composition would give one.
fn views_in(container: Retained<AnyObject>) -> (Views, Arc<Queue>) {
    let (wake, _heard) = futures::channel::mpsc::unbounded::<()>();
    let queue = Queue::new(wake);
    // SAFETY: plain messages to WebKit classes found by name, as `Views::new` sends them.
    let (world, page_world) = unsafe {
        let worlds = class(c"WKContentWorld");
        let world: Retained<AnyObject> = msg_send![worlds, worldWithName: &*ns(WORLD)];
        let page_world: Retained<AnyObject> = msg_send![worlds, pageWorld];
        (world, page_world)
    };
    let slot = Slot { surface: Surface, container, used: None };
    let views = Views {
        queue: queue.clone(),
        class: view_class().expect("the class of the view"),
        world,
        page_world,
        slots: RefCell::new(vec![slot]),
        views: RefCell::new(HashMap::new()),
        placed: RefCell::new(HashSet::new()),
    };
    (views, queue)
}

/// What came of one page: the events of its view, and the connections that reached the server while it was shown.
struct Seen {
    events: Vec<Event>,
    connections: usize,
}

/// A page is made into a view, shown at 640 x 200 for as long as `until` says no (and at most `limit`), and let go of.
fn show(views: &Views, queue: &Queue, server: &TcpListener, number: usize, source: &str, limit: Duration, until: impl Fn(&[Event]) -> bool) -> Seen {
    let key = Key { view: 1, card: number, page: 7 };
    let page = html::Page::of(source, &colors(), true).expect("a page");
    let view = views.make(key, &page, 0).expect("a view of the page");
    // SAFETY: `setFrame:` and `setHidden:` are the view's own; the real host puts a view the same way, from `place`.
    unsafe {
        let _: () = msg_send![&*view.web, setFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(640.0, 200.0))];
        let _: () = msg_send![&*view.web, setHidden: Bool::NO];
    }
    if let Some(slot) = views.slots.borrow_mut().get_mut(0) {
        slot.used = Some(key);
    }
    views.views.borrow_mut().insert(key, view);
    let mut seen = Seen { events: Vec::new(), connections: 0 };
    let start = Instant::now();
    while start.elapsed() < limit {
        pump(0.02);
        while server.accept().is_ok() {
            seen.connections += 1;
        }
        seen.events.extend(queue.take().into_iter().filter(|(from, _)| *from == key).map(|(_, event)| event));
        if until(&seen.events) {
            break;
        }
    }
    // A moment more, so that what comes after the first answer (a second connection, a late refusal) is heard too.
    let tail = Instant::now();
    while tail.elapsed() < crate::testkit::slack_for(Duration::from_millis(600)) {
        pump(0.02);
        while server.accept().is_ok() {
            seen.connections += 1;
        }
        seen.events.extend(queue.take().into_iter().filter(|(from, _)| *from == key).map(|(_, event)| event));
    }
    views.close(key);
    seen
}

fn refused(events: &[Event], why: Why) -> bool {
    events.iter().any(|event| matches!(event, Event::Refused(got) if *got == why) || matches!(event, Event::Beat { last: Some(got), refused: count, .. } if *got == why && *count > 0))
}

/// What one page of the list came to.
fn said<'a>(every: &'a [(&str, Seen)], name: &str) -> &'a Seen {
    &every.iter().find(|(found, _)| *found == name).expect("the page was run").1
}

/// Whether the code that runs now is on the main thread, where a web view is made and served.
fn on_the_main_thread() -> bool {
    // SAFETY: `NSThread`'s own class message, with no argument.
    let main: Bool = unsafe { msg_send![class(c"NSThread"), isMainThread] };
    main.as_bool()
}

/// Each page that a hostile visual would be is refused and counted by the real web view, and the server of the test hears nothing at all.
fn each_hostile_page_is_refused_and_counted_and_the_server_hears_nothing() {
    assert!(on_the_main_thread(), "the web view is made on the main thread");
    let (_window, container) = window_with_container();
    let (views, queue) = views_in(container);
    let server = TcpListener::bind("127.0.0.1:0").expect("a server on this computer");
    server.set_nonblocking(true).expect("a server that does not wait");
    let port = server.local_addr().expect("its address").port();
    // The server can hear: a connection that this test makes is counted, so that "none" below means something.
    let probe = std::net::TcpStream::connect(("127.0.0.1", port)).expect("a connection to the server of the test");
    pump(0.05);
    let mut heard = 0;
    while server.accept().is_ok() {
        heard += 1;
    }
    drop(probe);
    assert_eq!(heard, 1, "the server hears a connection that is made to it");

    let mut every: Vec<(&str, Seen)> = Vec::new();
    for (number, (name, body)) in PAGES.iter().enumerate() {
        let source = body.replace("@PORT@", &port.to_string());
        let wanted = *name;
        let seen = show(&views, &queue, &server, number, &source, Duration::from_secs(8), |events| match wanted {
            "chart" => events.iter().any(|event| matches!(event, Event::Beat { height, .. } if *height >= 123.0)),
            "link" => refused(events, Why::Link),
            "window" => refused(events, Why::Window),
            "form" => refused(events, Why::Form) || refused(events, Why::Network),
            "hint" => events.iter().any(|event| matches!(event, Event::Loaded)),
            _ => refused(events, Why::Network),
        });
        every.push((name, seen));
    }
    for (name, seen) in &every {
        println!("{name}: {:?} (connections: {})", seen.events, seen.connections);
    }
    let chart = said(&every, "chart");
    assert!(chart.events.iter().any(|event| matches!(event, Event::Loaded)), "the chart was loaded: {:?}", chart.events);
    assert!(
        chart.events.iter().any(|event| matches!(event, Event::Beat { height, refused: 0, .. } if *height >= 123.0)),
        "the watch script told the height of the page and that nothing was refused: {:?}",
        chart.events
    );
    assert!(!chart.events.iter().any(|event| matches!(event, Event::Refused(_) | Event::Failed(_) | Event::Crashed)), "{:?}", chart.events);
    assert!(refused(&said(&every, "fetch").events, Why::Network), "a fetch is refused as a request for an address: {:?}", said(&every, "fetch").events);
    assert!(refused(&said(&every, "image").events, Why::Network), "a picture from an address is refused as one: {:?}", said(&every, "image").events);
    assert!(refused(&said(&every, "link").events, Why::Link), "a click on a link is refused as a click: {:?}", said(&every, "link").events);
    assert!(refused(&said(&every, "window").events, Why::Window), "a window of its own is refused as one: {:?}", said(&every, "window").events);
    assert!(refused(&said(&every, "form").events, Why::Form) || refused(&said(&every, "form").events, Why::Network), "a form that is sent is refused: {:?}", said(&every, "form").events);
    assert!(said(&every, "hint").events.iter().any(|event| matches!(event, Event::Loaded)), "{:?}", said(&every, "hint").events);
    for (name, seen) in &every {
        assert_eq!(seen.connections, 0, "{name}: a connection reached the server of the test");
    }
}

/// A page that never ends says nothing, does not hold up the window, and goes with its view.
fn a_page_that_never_ends_says_nothing_and_goes_with_its_view() {
    assert!(on_the_main_thread(), "the web view is made on the main thread");
    let (_window, container) = window_with_container();
    let (views, queue) = views_in(container);
    let server = TcpListener::bind("127.0.0.1:0").expect("a server on this computer");
    server.set_nonblocking(true).expect("a server that does not wait");
    let started = Instant::now();
    let endless = show(&views, &queue, &server, 100, "<p>x</p><script>for (;;) {}</script>", Duration::from_secs(3), |_| false);
    // The page kept its own process busy for all of that time and the main thread of the window was never held up: the run loop served 3 seconds of 20 ms turns.
    assert!(started.elapsed() < crate::testkit::slack_for(Duration::from_secs(8)), "the window waited for the page: {:?}", started.elapsed());
    let beats = endless.events.iter().filter(|event| matches!(event, Event::Beat { .. })).count();
    assert!(!endless.events.iter().any(|event| matches!(event, Event::Loaded)) && beats <= 2, "a page that never ends has not loaded and stopped speaking at its start: {:?}", endless.events);
    // The window goes on: a page after it is shown as any other.
    let after = show(&views, &queue, &server, 101, PAGES[0].1, Duration::from_secs(8), |events| events.iter().any(|event| matches!(event, Event::Beat { height, .. } if *height >= 123.0)));
    assert!(after.events.iter().any(|event| matches!(event, Event::Loaded)), "{:?}", after.events);
    assert_eq!(endless.connections + after.connections, 0);
    assert!(views.views.borrow().is_empty(), "every view was let go of");
}

/// What tells this program, started again by the test below, to do the checks on its main thread instead of running the tests.
const MAIN: &str = "CURSIO_REAL_VIEW_CHECKS";

/// Brings in the system's WebKit, which only the build that shows native pages links (this program is not that build, and the host asks the runtime for the classes by their names).
fn load_web_kit() {
    // SAFETY: `NSBundle`'s own messages, with a path and no other argument.
    let loaded: Bool = unsafe {
        let bundle: Option<Retained<AnyObject>> = msg_send![class(c"NSBundle"), bundleWithPath: &*ns("/System/Library/Frameworks/WebKit.framework")];
        match bundle {
            Some(bundle) => msg_send![&*bundle, load],
            None => Bool::NO,
        }
    };
    assert!(loaded.as_bool(), "the system's WebKit was loaded");
}

/// The checks, in the order that they are told.
fn checks() {
    load_web_kit();
    each_hostile_page_is_refused_and_counted_and_the_server_hears_nothing();
    println!("the hostile pages: refused and counted, the server heard nothing");
    a_page_that_never_ends_says_nothing_and_goes_with_its_view();
    println!("the page that never ends: cut, and the window went on");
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
    std::process::exit(if verdict.is_ok() { 0 } else { 1 });
}

/// What a person sets to have the test do its work.
const ASKED: &str = "CURSIO_REAL_VIEW";

#[test]
fn the_real_web_view_refuses_what_a_hostile_visual_asks_for_and_the_window_goes_on() {
    if std::env::var_os(ASKED).is_none() {
        println!("SKIPPED: {ASKED} is not set, so no real web view was opened and nothing was checked");
        return;
    }
    let program = std::env::current_exe().expect("the path of this program");
    let said = std::env::temp_dir().join(format!("cursio-real-view-checks-{}.txt", std::process::id()));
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
        if started.elapsed() > Duration::from_secs(150) {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let words = std::fs::read_to_string(&said).unwrap_or_default();
    std::fs::remove_file(&said).ok();
    println!("{words}");
    assert!(status.is_some(), "the checks did not end in 150 seconds: {words}");
    assert!(status.is_some_and(|status| status.success()), "the checks failed: {words}");
}
