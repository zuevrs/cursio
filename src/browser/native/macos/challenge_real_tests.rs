//! The sheets that a site's request for a name and a password, and a certificate that cannot be checked, put on the window: cancelled and asked again, against the REAL web view of the system, a
//! REAL sheet and servers of this computer itself (nothing else is reached). The delegate (`Wire`) is the one that a page of the Browser has; what differs from a page is only the profile, which is
//! the web view's non-persistent store, so nothing of the run is kept on disk, and the window, a plain one that nobody sees (a sheet stands on any window; a page's window is GPUI's).
//!
//! What must hold: a sheet for a site that wants a name and a password shows the host and the place it names, and Cancel gives the page the site's own 401 page, with no name sent; the page can
//! ask again, and a wrong password asks again; the right one opens the page, and no name or password is written anywhere. A server of this computer whose certificate cannot be checked is
//! asked about in a sheet; Cancel fails the page and puts no exception in the list; the page asks again, Continue opens it, and the exception (which is the tab's own and only in its memory) is
//! not the next tab's. The trust settings of this Mac are the same before and after, and the temporary certificate and its key are deleted.
//!
//! It does nothing unless `CURSIO_REAL_VIEW` is set, because it needs the system's web view and a window server, and it takes some seconds (see `web_view/real_tests.rs`, the same way: this
//! very program is started again with `MAIN` in its environment and a function that the system runs before `main` does the checks on the main thread). Run it on a Mac, alone:
//! `CURSIO_REAL_VIEW=1 cargo test --locked --release --features offscreen challenge_real_tests -- --nocapture`. `CURSIO_REAL_VIEW_PICTURES=DIR` also writes a picture of each sheet there.
use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the site is told is the right name and password: `synthetic-user:synthetic-pass`, as a request carries them (`Authorization: Basic ...`).
const RIGHT: &str = "Basic c3ludGhldGljLXVzZXI6c3ludGhldGljLXBhc3M=";
const RIGHT_NAME: &str = "synthetic-user";
const RIGHT_PASSWORD: &str = "synthetic-pass";
const WRONG_PASSWORD: &str = "wrong-pass";
/// The place that the site says it asks a password for.
const REALM: &str = "Synthetic area";

/// What a server of the test heard of one request.
#[derive(Clone, Debug)]
struct Request {
    path: String,
    authorization: Option<String>,
}

/// A server on this computer that answers 401, with a request for a name and a password, to a request that has none or a wrong one, and 200 to the right one. It hears nothing but what comes to
/// its own port, on the loopback address.
struct Loopback {
    port: u16,
    heard: Arc<Mutex<Vec<Request>>>,
    stop: Arc<AtomicBool>,
}

impl Loopback {
    fn start() -> Loopback {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a server on this computer");
        let port = listener.local_addr().expect("its address").port();
        listener.set_nonblocking(true).expect("a server that does not wait");
        let heard: Arc<Mutex<Vec<Request>>> = Arc::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (told, ended) = (heard.clone(), stop.clone());
        std::thread::spawn(move || {
            while !ended.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let told = told.clone();
                        std::thread::spawn(move || answer(stream, &told));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(10)),
                }
            }
        });
        Loopback { port, heard, stop }
    }

    fn address(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }

    /// The requests for the page itself that the server has heard, in order.
    fn requests(&self) -> Vec<Request> {
        self.heard.lock().map(|heard| heard.iter().filter(|request| request.path == "/").cloned().collect()).unwrap_or_default()
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// One request of a connection: read, written down, and answered as the site would.
fn answer(mut stream: TcpStream, heard: &Mutex<Vec<Request>>) {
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
    let mut lines = text.lines();
    let path = lines.next().unwrap_or_default().split_whitespace().nth(1).unwrap_or("/").to_string();
    let authorization = lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("authorization").then(|| value.trim().to_string())
    });
    if let Ok(mut heard) = heard.lock() {
        heard.push(Request { path, authorization: authorization.clone() });
    }
    let (status, extra, body) = if authorization.as_deref() == Some(RIGHT) {
        ("200 OK", String::new(), "<!doctype html><title>signed in</title><p>the page that needed a name and a password</p>")
    } else {
        ("401 Unauthorized", format!("WWW-Authenticate: Basic realm=\"{REALM}\"\r\n"), "<!doctype html><title>401 page</title><p>a name and a password are needed here</p>")
    };
    let response = format!("HTTP/1.1 {status}\r\n{extra}Content-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

/// A server of this computer that speaks TLS with a certificate made for this run (a program of the system, `python3`, serves it; the certificate and its key are in a folder of their own that is
/// deleted when this is dropped, and nothing installs them anywhere).
struct Secure {
    child: Child,
    folder: std::path::PathBuf,
    port: u16,
    lines: Arc<Mutex<Vec<String>>>,
}

/// The program of the secure server: it prints `PORT n` when it listens and `GET /path` for each request that got through the handshake.
const SECURE_SERVER: &str = r#"
import http.server, ssl, sys
class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = b"<!doctype html><title>secure page</title><p>served over a certificate that nobody trusts</p>"
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(body)
        print("GET " + self.path, flush=True)
    def log_message(self, *args):
        pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(sys.argv[1], sys.argv[2])
server.socket = context.wrap_socket(server.socket, server_side=True)
server.socket.settimeout(8)
print("PORT", server.server_address[1], flush=True)
server.serve_forever()
"#;

impl Secure {
    fn start() -> Secure {
        let folder = std::env::temp_dir().join(format!("cursio-real-challenge-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder for the temporary certificate");
        let (cert, key) = (folder.join("cert.pem"), folder.join("key.pem"));
        let made = |extra: &[&str]| {
            Command::new("/usr/bin/openssl")
                .args(["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1", "-subj", "/CN=127.0.0.1", "-keyout"])
                .arg(&key)
                .arg("-out")
                .arg(&cert)
                .args(extra)
                .stdin(Stdio::null())
                .output()
                .map(|out| out.status.success())
                .unwrap_or(false)
        };
        assert!(made(&["-addext", "subjectAltName=IP:127.0.0.1"]) || made(&[]), "a temporary certificate was made");
        let mut child = Command::new("/usr/bin/python3")
            .args(["-B", "-c", SECURE_SERVER])
            .arg(&cert)
            .arg(&key)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the program of the secure server");
        let lines: Arc<Mutex<Vec<String>>> = Arc::default();
        let said = child.stdout.take().expect("what the server says");
        let kept = lines.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(said).lines().map_while(Result::ok) {
                if let Ok(mut kept) = kept.lock() {
                    kept.push(line);
                }
            }
        });
        let began = Instant::now();
        let port = loop {
            let port = lines.lock().ok().and_then(|lines| lines.iter().find_map(|line| line.strip_prefix("PORT ").and_then(|port| port.trim().parse::<u16>().ok())));
            if let Some(port) = port {
                break port;
            }
            assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(15)), "the secure server listens");
            std::thread::sleep(Duration::from_millis(50));
        };
        Secure { child, folder, port, lines }
    }

    fn address(&self) -> String {
        format!("https://127.0.0.1:{}/", self.port)
    }

    /// The requests that got through the handshake and reached the server's page.
    fn requests(&self) -> usize {
        self.lines.lock().map(|lines| lines.iter().filter(|line| line.starts_with("GET ")).count()).unwrap_or(0)
    }
}

impl Drop for Secure {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Lets the main thread's run loop serve the callbacks of the web view for `seconds`.
fn pump(seconds: f64) {
    // SAFETY: `NSRunLoop` and `NSDate` are Foundation's own; the run loop of the main thread is what serves the callbacks of a web view and the end of a sheet.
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

/// A window that nobody sees, with a web view in it that has the delegate of a page of the Browser and the profile of a run that keeps nothing.
struct Stage {
    window: Retained<AnyObject>,
    web: Retained<AnyObject>,
    wire: Retained<Wire>,
    events: Arc<Events>,
    /// The profile of the page: the web view's own store that keeps nothing on disk, which the tabs of one profile share.
    store: Retained<AnyObject>,
}

impl Stage {
    /// A tab of a profile of its own.
    fn new() -> Stage {
        // SAFETY: `nonPersistentDataStore` is a class message of `WKWebsiteDataStore`; it answers a store that keeps nothing on disk.
        let store: Retained<AnyObject> = unsafe { msg_send![class(c"WKWebsiteDataStore").expect("WKWebsiteDataStore"), nonPersistentDataStore] };
        Stage::in_store(store)
    }

    /// Another tab of the same profile, with a window and a delegate of its own.
    fn beside(&self) -> Stage {
        Stage::in_store(self.store.clone())
    }

    fn in_store(store: Retained<AnyObject>) -> Stage {
        let (wake, _heard) = futures::channel::mpsc::unbounded::<()>();
        let events = Events::new(wake);
        let wire = Wire::new(events.clone(), 1);
        // SAFETY: plain AppKit and WebKit messages, to classes found by name, with the arguments their headers say, on the main thread; the window is kept by the stage as long as the web view is used.
        let (window, web) = unsafe {
            let app: Retained<AnyObject> = msg_send![class(c"NSApplication").expect("NSApplication"), sharedApplication];
            // `NSApplicationActivationPolicyAccessory`: no icon in the Dock and no menu bar for the test, and a window may stand.
            let _: Bool = msg_send![&*app, setActivationPolicy: 1isize];
            let rect = NSRect::new(NSPoint::new(60.0, 60.0), NSSize::new(640.0, 360.0));
            let allocated: Allocated<AnyObject> = msg_send![class(c"NSWindow").expect("NSWindow"), alloc];
            // Titled and buffered: a window that a sheet can stand on.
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
            // Behind every other window, as the precedent does: it is shown, and no one's work is in the way.
            let _: () = msg_send![&*window, orderBack: None::<&AnyObject>];
            (window, web)
        };
        Stage { window, web, wire, events, store }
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

    /// The sheet that stands on the window now.
    fn sheet(&self) -> Option<Retained<AnyObject>> {
        // SAFETY: `attachedSheet` is the window's own.
        unsafe { msg_send![&*self.window, attachedSheet] }
    }

    /// Waits for a sheet that is not `old` (the one that is just ending, or none).
    fn new_sheet(&self, old: Option<&Retained<AnyObject>>) -> Option<Retained<AnyObject>> {
        let mut found = None;
        wait_for(Duration::from_secs(20), || {
            found = self.sheet().filter(|sheet| old.is_none_or(|old| !std::ptr::eq(Retained::as_ptr(sheet), Retained::as_ptr(old))));
            found.is_some()
        });
        found
    }

    /// What the window was told of the page since the last look, each event as a line of words.
    fn heard(&self, told: &mut Vec<String>) {
        for event in self.events.take() {
            told.push(format!("{event:?}"));
        }
    }
}

/// What a sheet is made of, as a person sees it.
struct Parts {
    words: Vec<String>,
    buttons: Vec<(String, Retained<AnyObject>)>,
    fields: Vec<Retained<AnyObject>>,
}

impl Parts {
    fn titles(&self) -> Vec<String> {
        self.buttons.iter().map(|(title, _)| title.clone()).collect()
    }

    fn describe(&self) -> String {
        format!("words {:?}, buttons {:?}, {} line(s) to type in", self.words, self.titles(), self.fields.len())
    }
}

/// Every view below `root`, each before the views in it, in the order that they were put in.
fn views_below(root: &AnyObject, found: &mut Vec<Retained<AnyObject>>) {
    // SAFETY: `subviews` is the view's own and answers an array of views, read by `count` and `objectAtIndex:` on the main thread.
    unsafe {
        let subviews: Option<Retained<AnyObject>> = msg_send![root, subviews];
        let Some(subviews) = subviews else { return };
        let count: usize = msg_send![&*subviews, count];
        for index in 0..count {
            let view: Option<Retained<AnyObject>> = msg_send![&*subviews, objectAtIndex: index];
            if let Some(view) = view {
                found.push(view.clone());
                views_below(&view, found);
            }
        }
    }
}

fn is_a(object: &AnyObject, name: &CStr) -> bool {
    let Ok(class) = class(name) else { return false };
    // SAFETY: `isKindOfClass:` is NSObject's own.
    let yes: Bool = unsafe { msg_send![object, isKindOfClass: class] };
    yes.as_bool()
}

/// The words, the buttons (the first, which says yes, is the one at the right) and the lines to type in of a sheet.
fn parts_of(sheet: &AnyObject) -> Parts {
    let mut views = Vec::new();
    // SAFETY: `contentView` is the window's own.
    let content: Option<Retained<AnyObject>> = unsafe { msg_send![sheet, contentView] };
    if let Some(content) = content {
        views_below(&content, &mut views);
    }
    let (mut words, mut buttons, mut fields) = (Vec::new(), Vec::new(), Vec::new());
    for view in views {
        // SAFETY: `isHidden`, `frame`, `title`, `isEditable` and `stringValue` are the views' own, asked of a button or a text field only (the kind is checked first).
        unsafe {
            let hidden: Bool = msg_send![&*view, isHidden];
            if hidden.as_bool() {
                continue;
            }
            if is_a(&view, c"NSButton") {
                let frame: NSRect = msg_send![&*view, frame];
                let title: Option<Retained<AnyObject>> = msg_send![&*view, title];
                buttons.push((frame.origin.x, title.as_deref().map(text_of).unwrap_or_default(), view.clone()));
            } else if is_a(&view, c"NSTextField") {
                let editable: Bool = msg_send![&*view, isEditable];
                if editable.as_bool() {
                    fields.push(view.clone());
                } else {
                    let text: Option<Retained<AnyObject>> = msg_send![&*view, stringValue];
                    let text = text.as_deref().map(text_of).unwrap_or_default();
                    if !text.is_empty() {
                        words.push(text);
                    }
                }
            }
        }
    }
    buttons.sort_by(|one, other| other.0.total_cmp(&one.0));
    Parts { words, buttons: buttons.into_iter().map(|(_, title, view)| (title, view)).collect(), fields }
}

/// The press of the `index`th button, from the first, as a hand's click on it.
fn press(parts: &Parts, index: usize) {
    let (title, button) = parts.buttons.get(index).unwrap_or_else(|| panic!("the sheet has no button {index}: {}", parts.describe()));
    println!("  press: {title:?}");
    // SAFETY: `performClick:` is the button's own; nobody is the sender.
    unsafe {
        let _: () = msg_send![&**button, performClick: None::<&AnyObject>];
    }
}

/// What is typed in the `index`th line of a sheet.
fn type_in(parts: &Parts, index: usize, text: &str) {
    let field = parts.fields.get(index).unwrap_or_else(|| panic!("the sheet has no line {index}: {}", parts.describe()));
    // SAFETY: `setStringValue:` is the field's own, given a string.
    unsafe {
        let _: () = msg_send![&**field, setStringValue: &*ns(text)];
    }
}

/// A picture of a sheet, drawn from its own views (nothing of the screen is taken), when `CURSIO_REAL_VIEW_PICTURES` names a folder to put it in.
fn picture(sheet: &AnyObject, name: &str) {
    let Some(folder) = std::env::var_os("CURSIO_REAL_VIEW_PICTURES") else { return };
    let drawn = || -> Option<Vec<u8>> {
        // SAFETY: `contentView`, `bounds`, `bitmapImageRepForCachingDisplayInRect:`, `cacheDisplayInRect:toBitmapImageRep:`, `representationUsingType:properties:`, `length` and `bytes` are the views',
        // the bitmap's and the data's own, given what their headers say; the bytes are copied before the data goes.
        unsafe {
            let content: Option<Retained<AnyObject>> = msg_send![sheet, contentView];
            let content = content?;
            let bounds: NSRect = msg_send![&*content, bounds];
            let rep: Option<Retained<AnyObject>> = msg_send![&*content, bitmapImageRepForCachingDisplayInRect: bounds];
            let rep = rep?;
            let _: () = msg_send![&*content, cacheDisplayInRect: bounds, toBitmapImageRep: &*rep];
            let dictionary: Option<Retained<AnyObject>> = msg_send![class(c"NSDictionary").ok()?, dictionary];
            let dictionary = dictionary?;
            // `NSBitmapImageFileTypePNG`.
            let data: Option<Retained<AnyObject>> = msg_send![&*rep, representationUsingType: 4usize, properties: &*dictionary];
            let data = data?;
            let length: usize = msg_send![&*data, length];
            let bytes: *const c_void = msg_send![&*data, bytes];
            (!bytes.is_null()).then(|| std::slice::from_raw_parts(bytes.cast::<u8>(), length).to_vec())
        }
    };
    match drawn() {
        Some(png) => {
            let to = std::path::Path::new(&folder).join(format!("{name}.png"));
            match std::fs::write(&to, png) {
                Ok(()) => println!("  picture: {}", to.display()),
                Err(error) => println!("  picture: not written ({error})"),
            }
        }
        None => println!("  picture: the sheet could not be drawn to a picture"),
    }
}

/// What the Mac says of what it trusts, as the `security` program of the system prints it (nothing is changed by asking): the settings of the person and of the computer.
fn system_trust() -> String {
    let said = |args: &[&str]| {
        let out = Command::new("/usr/bin/security").args(args).stdin(Stdio::null()).output().expect("the system's security program");
        format!("{:?} {}{}", out.status.code(), String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
    };
    format!("person: {}\ncomputer: {}", said(&["dump-trust-settings"]), said(&["dump-trust-settings", "-d"]))
}

/// A site that asks for a name and a password: the sheet that says so, Cancel, and the same page asked for again.
fn a_site_that_asks_for_a_password_is_asked_for_in_a_sheet_that_cancels_and_asks_again() {
    let site = Loopback::start();
    let stage = Stage::new();
    let words = dialogs::sign_in("127.0.0.1", REALM);
    println!("the sign-in sheet, at {}", site.address());

    // The first ask: the sheet comes, with the host and the place the site names.
    stage.load(&site.address());
    let first = stage.new_sheet(None).expect("the sheet that asks for a name and a password was shown");
    let parts = parts_of(&first);
    println!("  sheet: {}", parts.describe());
    picture(&first, "sign-in");
    assert!(parts.words.iter().any(|said| said == &words.title), "the sheet says whose request it is ({:?}): {}", words.title, parts.describe());
    assert!(parts.words.iter().any(|said| said == &words.message), "the sheet says the place that the site names ({:?}): {}", words.message, parts.describe());
    assert_eq!(parts.titles(), words.buttons, "the buttons are the sign-in's own: {}", parts.describe());
    assert_eq!(parts.fields.len(), 2, "a name and a password are asked for: {}", parts.describe());
    assert!(stage.title().is_empty() || stage.title() == "401 page", "the page waits for the answer: {:?}", stage.title());
    assert!(site.requests().iter().all(|heard| heard.authorization.is_none()), "nothing was sent before the answer");

    // Cancel: the site's own 401 page, and no name was sent; no sheet comes back by itself.
    press(&parts, 1);
    assert!(wait_for(Duration::from_secs(15), || stage.sheet().is_none()), "the sheet went away on Cancel");
    assert!(wait_for(Duration::from_secs(20), || stage.title() == "401 page" && !stage.loading()), "Cancel gave the page the 401 page of the site: {:?}", stage.title());
    assert!(stays(1.0, || stage.sheet().is_none()), "no sheet came back by itself");
    let after_cancel = site.requests();
    println!("  after Cancel: the page is {:?}, the site heard {} request(s), names sent: {}", stage.title(), after_cancel.len(), after_cancel.iter().filter(|heard| heard.authorization.is_some()).count());
    assert!(after_cancel.iter().all(|heard| heard.authorization.is_none()), "Cancel sent no name and no password");

    // Ask again (the person loads the page again), and give a wrong password: the site says 401 again and the sheet asks again.
    let before = site.requests().len();
    stage.load(&site.address());
    let second = stage.new_sheet(None).expect("the page asked again after Cancel");
    let parts = parts_of(&second);
    println!("  asked again: {}", parts.describe());
    type_in(&parts, 0, RIGHT_NAME);
    type_in(&parts, 1, WRONG_PASSWORD);
    press(&parts, 0);
    let third = stage.new_sheet(Some(&second)).expect("a wrong password was asked about again");
    let parts = parts_of(&third);
    println!("  after a wrong password: {}", parts.describe());
    assert!(
        site.requests().iter().skip(before).any(|heard| heard.authorization.as_deref().is_some_and(|sent| sent.starts_with("Basic ") && sent != RIGHT)),
        "the wrong password was sent once, and the site refused it: {:?}",
        site.requests()
    );
    picture(&third, "sign-in-again");

    // The right one: the page opens, and the site has heard the right name and password.
    type_in(&parts, 0, RIGHT_NAME);
    type_in(&parts, 1, RIGHT_PASSWORD);
    press(&parts, 0);
    assert!(wait_for(Duration::from_secs(20), || stage.title() == "signed in" && !stage.loading()), "the right name and password opened the page: {:?}", stage.title());
    assert!(stays(1.0, || stage.sheet().is_none()), "no sheet is left once the page is open");
    let heard = site.requests();
    println!("  signed in: the page is {:?}; the site heard {} request(s)", stage.title(), heard.len());
    assert!(heard.iter().any(|heard| heard.authorization.as_deref() == Some(RIGHT)), "the right name and password reached the site: {heard:?}");
    assert!(stage.wire.ivars().sheets.borrow().is_empty(), "no sheet is held by the delegate once the answers are in");

    // Nothing was kept for later but the web view's memory: a tab of another profile (a new store that keeps nothing) is asked again for the same page, and says no to it.
    let other = Stage::new();
    other.load(&site.address());
    let asked = other.new_sheet(None).expect("a profile that was not signed in is asked: the name and the password were not kept anywhere else");
    println!("  another profile: asked again ({})", parts_of(&asked).describe());
    press(&parts_of(&asked), 1);
    assert!(wait_for(Duration::from_secs(15), || other.sheet().is_none()), "the other profile's sheet went away on Cancel");
    assert!(wait_for(Duration::from_secs(20), || other.title() == "401 page" && !other.loading()), "the other profile has the 401 page: {:?}", other.title());
}

/// What a check of the certificate sheet has found that is not as it should be. Each finding is said as it is met and the test fails at the end with all of them, so that one run says everything there is
/// to say about the flow, and a step that cannot be done (no sheet came) only leaves out the steps that need it.
#[derive(Default)]
struct Seen {
    missed: Vec<String>,
}

impl Seen {
    fn holds(&mut self, ok: bool, what: &str) -> bool {
        println!("  {}: {what}", if ok { "ok" } else { "MISSED" });
        if !ok {
            self.missed.push(what.to_string());
        }
        ok
    }
}

/// Puts away the sheets that stand on the tab (Cancel on each), so that the next step begins with none. At most three: a page that asks without end is a finding, not a loop.
fn put_away(stage: &Stage, seen: &mut Seen) {
    for _ in 0..3 {
        let Some(sheet) = stage.sheet() else { return };
        let parts = parts_of(&sheet);
        println!("  a sheet stands: {}", parts.describe());
        press(&parts, 1);
        seen.holds(wait_for(Duration::from_secs(15), || stage.sheet().is_none() || !std::ptr::eq(Retained::as_ptr(&sheet), Retained::as_ptr(&stage.sheet().unwrap()))), "a sheet that was put away went");
    }
}

/// A server of this computer whose certificate cannot be checked: the sheet, Cancel, the page asked for again, Continue, and the next tab asks again.
fn a_certificate_that_cannot_be_checked_is_asked_about_in_a_sheet_that_cancels_and_asks_again(seen: &mut Seen) {
    let secure = Secure::start();
    let stage = Stage::new();
    let words = dialogs::certificate("127.0.0.1");
    let server = format!("127.0.0.1:{}", secure.port);
    println!("the certificate sheet, at {}", secure.address());

    stage.load(&secure.address());
    let Some(first) = stage.new_sheet(None) else {
        seen.holds(false, "the sheet that asks about the certificate was shown");
        return;
    };
    let parts = parts_of(&first);
    println!("  sheet: {}", parts.describe());
    picture(&first, "certificate");
    seen.holds(parts.words.contains(&words.title), "the sheet says whose certificate it is");
    seen.holds(parts.words.contains(&words.message), "the sheet says to go on only for a server of one's own");
    seen.holds(parts.titles() == words.buttons, "the first button goes on and the second does not");
    seen.holds(parts.fields.is_empty(), "no line is asked for");
    seen.holds(stage.wire.ivars().trusted.borrow().is_empty(), "nothing is trusted before the answer");

    // Cancel: no exception is made, the server's page is never reached, the load ends with the failure that says why, and the same question is not put a second time (WebKit asks twice for one load).
    press(&parts, 1);
    seen.holds(wait_for(Duration::from_secs(15), || stage.sheet().is_none()), "the sheet went away on Cancel");
    let words = failure_words("NSURLErrorDomain", -1202, "");
    let mut told = Vec::new();
    let failed = wait_for(Duration::from_secs(20), || {
        stage.heard(&mut told);
        told.iter().any(|event| event.contains(&words))
    });
    stage.heard(&mut told);
    println!("  after Cancel: the window was told {told:?}; the page is {:?}, loading: {}, a sheet stands again: {}", stage.title(), stage.loading(), stage.sheet().is_some());
    seen.holds(failed, "Cancel ended the load with the failure that says the site's certificate is not valid");
    seen.holds(stage.sheet().is_none(), "the same question was not put to the person a second time");
    seen.holds(!stage.loading(), "the page is not left loading after Cancel");
    seen.holds(stage.wire.ivars().trusted.borrow().is_empty(), "Cancel made no exception");
    seen.holds(secure.requests() == 0, "no request reached the server's page after Cancel");
    seen.holds(stage.title() != "secure page", "the server's page was not shown after Cancel");
    put_away(&stage, seen);
    seen.holds(stays(1.0, || stage.sheet().is_none()), "no sheet came back by itself");

    // Ask again: a new sheet, and Continue opens the page; the exception is the tab's own, in its memory, under the server's address.
    stage.load(&secure.address());
    match stage.new_sheet(None) {
        None => {
            seen.holds(false, "the page asked again after Cancel");
        }
        Some(second) => {
            let parts = parts_of(&second);
            println!("  asked again: {}", parts.describe());
            press(&parts, 0);
            seen.holds(wait_for(Duration::from_secs(20), || stage.title() == "secure page" && !stage.loading()), "Continue opened the page");
            println!("  after Continue: the page is {:?}; exceptions: {:?}; the server's page was reached {} time(s)", stage.title(), stage.wire.ivars().trusted.borrow(), secure.requests());
            seen.holds(*stage.wire.ivars().trusted.borrow() == vec![server.clone()], "one exception, for this server and port, in the tab's memory");
            seen.holds(secure.requests() >= 1, "the server's page was reached once the person went on");

            // The same tab does not ask again for the same server.
            let reached = secure.requests();
            stage.load(&secure.address());
            seen.holds(wait_for(Duration::from_secs(20), || secure.requests() > reached), "the same tab went on to the server again");
            seen.holds(stays(1.0, || stage.sheet().is_none()), "the same tab did not ask again");
        }
    }
    put_away(&stage, seen);

    // Another tab of the same profile has no exception in its own list. Whether the web view's session asks it again is told, not required: either way nothing is written.
    let other = stage.beside();
    other.load(&secure.address());
    let asked = wait_for(Duration::from_secs(20), || other.sheet().is_some() || other.title() == "secure page");
    seen.holds(asked, "another tab was either asked or let through");
    match other.sheet() {
        Some(again) => {
            println!("  another tab: asked again ({}), its exceptions: {:?}", parts_of(&again).describe(), other.wire.ivars().trusted.borrow());
            put_away(&other, seen);
        }
        None => println!("  another tab: let through by the web view's session without a question; its own list of exceptions: {:?}", other.wire.ivars().trusted.borrow()),
    }
    seen.holds(other.wire.ivars().trusted.borrow().is_empty(), "the other tab's own list has no exception");

    // A profile of another run, which has no session with the first, is asked again and says no.
    let elsewhere = Stage::new();
    elsewhere.load(&secure.address());
    match elsewhere.new_sheet(None) {
        None => {
            seen.holds(false, "a new profile is asked: the exception was not kept anywhere else");
        }
        Some(asked) => {
            println!("  another profile: asked again ({})", parts_of(&asked).describe());
            put_away(&elsewhere, seen);
            seen.holds(elsewhere.wire.ivars().trusted.borrow().is_empty(), "the other profile made no exception");
        }
    }
}

/// What tells this program, started again by the test below, to do the checks on its main thread instead of running the tests.
const MAIN: &str = "CURSIO_REAL_CHALLENGE_CHECKS";

/// The checks, in the order that they are told. The Mac's trust settings are looked at before and after: none of them changes them.
fn checks() {
    load_web_kit();
    let before = system_trust();
    a_site_that_asks_for_a_password_is_asked_for_in_a_sheet_that_cancels_and_asks_again();
    println!("the sign-in sheet: cancelled, asked again, a wrong password asked again, the right one let in");
    let mut seen = Seen::default();
    a_certificate_that_cannot_be_checked_is_asked_about_in_a_sheet_that_cancels_and_asks_again(&mut seen);
    let after = system_trust();
    assert_eq!(before, after, "the trust settings of this Mac changed");
    println!("the trust settings of this Mac: the same before and after");
    assert!(seen.missed.is_empty(), "the certificate sheet was not as it should be: {:?}", seen.missed);
    println!("the certificate sheet: cancelled, asked again, gone on, and the exception is the tab's own");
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
fn a_sign_in_sheet_and_a_certificate_sheet_cancel_and_ask_again_in_a_real_window() {
    if std::env::var_os(ASKED).is_none() {
        println!("SKIPPED: {ASKED} is not set, so no real web view was opened and nothing was checked");
        return;
    }
    let program = std::env::current_exe().expect("the path of this program");
    let said = std::env::temp_dir().join(format!("cursio-real-challenge-checks-{}.txt", std::process::id()));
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
