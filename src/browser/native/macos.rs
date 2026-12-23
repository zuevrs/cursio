//! The person's pages on the Mac: one `WKWebView` for each tab, all in the container view that the window's composition gives (`Window::enable_window_composition`: a layer-backed `NSView`
//! that clips what is in it, between the window's own content and its overlays, so a popover of the window is drawn OVER the page). WebKit is linked only by a build made for it
//! (the feature `native-browser`, the one whose window can layer a view over its own drawing); any other build carries no part of it, finds none of its classes and answers that it cannot
//! show a native page, and no build opens a library by a name at run time. The classes are named and called by `msg_send!` and nothing in this file is typed by a binding crate, which a
//! build with no network does not have.
//!
//! Every callback of the system lands in `Wire`, which does nothing but turn it into an `Event` for the window: no window code runs inside WebKit's calls. What a page may be taken to
//! is decided by `model::navigation`, never here.

use super::challenge::{self, Method, Reply};
use super::dialogs::{self, Kind, Line, Words};
use super::model::{self, Caps, Change, Navigation, Place, Refusal, TabId};
use super::{Event, Events, Go, Holder, Host, KeyFacts, Took};
use super::capture;
use block2::{DynBlock, RcBlock};
use gpui_kit::{Bounds, Pixels, Window, px};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send, sel};
use objc2_foundation::{NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_void};
use std::path::Path;
use std::ptr::{NonNull, null_mut};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What the decision handlers of WebKit are given: `WKNavigationActionPolicy` and `WKNavigationResponsePolicy` are both these.
const CANCEL: isize = 0;
const ALLOW: isize = 1;

/// What a sheet ends with when nobody chose (`NSModalResponseCancel`), and what a page's dialog is answered with when no sheet could be shown.
const NO_ANSWER: isize = 0;

/// What a challenge of a site is answered with (`NSURLSessionAuthChallengeDisposition`): the credential that is handed over, or the system's own way (which, for a password that nobody
/// gave, is the site's answer to a request without one: its 401 page, and for a certificate that cannot be checked the failure that the page says).
const USE_CREDENTIAL: isize = 0;
const DEFAULT_HANDLING: isize = 1;

/// How long a name and password that a person typed for a site are kept (`NSURLCredentialPersistenceForSession`): in the web view's memory until the program ends, so that the next file of
/// the same page does not ask again. Nothing is written to the Keychain or to a file; `NSURLCredentialPersistenceNone` would ask once for every file of the page.
const FOR_THE_RUN: usize = 1;

/// The name of the world that the pick's script runs in, and of the handler that it talks through: a page's own scripts are in another world and can neither see them nor answer.
const WORLD: &str = "cursio-pick";

/// What of a web view is watched (key-value observing): the page's title, address, whether it loads, and whether it can go back and forward. A page that changes its address with
/// no navigation (`history.pushState`) changes no other way that a delegate hears of.
const WATCHED: [&str; 5] = ["title", "URL", "loading", "canGoBack", "canGoForward"];

/// A web view that has nothing to show yet, where the pane's ground is not known: a page that is the colour of the system's own, so that a new tab is not a white block in a dark window.
/// Once the ground is known the page is `blank_page`, which is the pane's own colour whatever the system's is.
const BLANK: &str = "<!doctype html><meta charset=utf-8><meta name=color-scheme content=\"light dark\"><body style=\"background:Canvas\"></body>";

/// The blank page of a web view that has nothing to show yet: the colour of the pane's ground (`Host::ground`), not the system's (`Canvas` is white in a light system whatever theme the
/// window wears, which was the white that a new tab showed in a dark window), and its scheme the ground's own, so that what the page draws by itself (a scrollbar) is of the same kind.
/// Where the ground is not known yet it is `BLANK`.
fn blank_page(ground: Option<[u8; 4]>) -> std::borrow::Cow<'static, str> {
    let Some([red, green, blue, _]) = ground else { return std::borrow::Cow::Borrowed(BLANK) };
    // The weights of the eye on sRGB bytes: enough to tell a dark ground from a light one, which is all that is asked.
    let light = 0.2126 * f32::from(red) + 0.7152 * f32::from(green) + 0.0722 * f32::from(blue) >= 128.0;
    std::borrow::Cow::Owned(format!(
        "<!doctype html><meta charset=utf-8><meta name=color-scheme content=\"{}\"><body style=\"background:rgb({red},{green},{blue})\"></body>",
        if light { "light" } else { "dark" }
    ))
}

/// The version that a page's scripts are told the browser is, in the way that Safari says it: a site that tells browsers by this word takes the page for Safari's own.
const SAFARI: &str = "Version/18.0 Safari/605.1.15";

/// The application name that a web view puts at the end of its user agent: the version in the way Safari says it (above), then this program and its own version, so that the user agent names
/// who is asking and not only a browser that it is not (`Version/18.0 Safari/605.1.15 Cursio/0.1.0`).
fn application_name(version: &str) -> String {
    format!("{SAFARI} Cursio/{version}")
}

// The system's WebKit, linked as the other frameworks of the program are (and only by the build that shows native pages: no other carries it, and no web view is made by the link alone).
#[cfg(feature = "native-browser")]
#[link(name = "WebKit", kind = "framework")]
unsafe extern "C" {}

/// Whether WebKit is there to be called: this build carries it and the system answers to the name of its view. False in every other build.
fn webkit() -> bool {
    #[cfg(feature = "native-browser")]
    {
        AnyClass::get(c"WKWebView").is_some()
    }
    #[cfg(not(feature = "native-browser"))]
    {
        false
    }
}

fn class(name: &CStr) -> Result<&'static AnyClass, String> {
    AnyClass::get(name).ok_or_else(|| format!("the system has no {}", name.to_string_lossy()))
}

/// The page's own world: where the scripts of the page itself run, and where a record of its requests has to be to see the page's `fetch` and `XMLHttpRequest`.
fn page_world() -> Option<Retained<AnyObject>> {
    let world = class(c"WKContentWorld").ok()?;
    // SAFETY: `pageWorld` is a class method that answers the page's world.
    unsafe { msg_send![world, pageWorld] }
}

/// Puts the record's script into a web view (`Some`), or takes the record out of it (`None`), for the delegate `wire` that the page tells the window through. The handler of the record stands in the
/// page's own world, and the script is made a user script of that world, run at the start of every document of the main frame and in the document that is there. What an earlier record put into
/// the view goes first, whichever way this goes: the window puts no other user script in a page, so all of them are the record's. False where the system cannot do it. A function of its own so that
/// a real web view can be asked in a test (`record_real_tests`).
fn put_record(web: &AnyObject, wire: &Wire, script: Option<&str>) -> bool {
    let Some(world) = page_world() else { return false };
    // SAFETY: plain messages to the web view's own configuration and user content controller, with the arguments their headers say; the script is a string, the handler is the page's delegate (which the
    // controller holds until the handler is removed here or with the view), and a user script is made with the class that `sees` found.
    unsafe {
        let configuration: Option<Retained<AnyObject>> = msg_send![web, configuration];
        let controller: Option<Retained<AnyObject>> = configuration.as_deref().and_then(|configuration| msg_send![configuration, userContentController]);
        let Some(controller) = controller else { return false };
        let _: () = msg_send![&*controller, removeScriptMessageHandlerForName: &*ns(capture::HANDLER), contentWorld: &*world];
        let _: () = msg_send![&*controller, removeAllUserScripts];
        let Some(source) = script else {
            let _: () = msg_send![web, evaluateJavaScript: &*ns(capture::UNSHIM), inFrame: None::<&AnyObject>, inContentWorld: &*world, completionHandler: None::<&DynBlock<dyn Fn(*mut AnyObject, *mut AnyObject)>>];
            return true;
        };
        if source.is_empty() {
            return false;
        }
        let Ok(user_class) = class(c"WKUserScript") else { return false };
        let _: () = msg_send![&*controller, addScriptMessageHandler: wire, contentWorld: &*world, name: &*ns(capture::HANDLER)];
        let allocated: Allocated<AnyObject> = msg_send![user_class, alloc];
        // At the start of the document (0), in the main frame only: the page's own scripts, and not what a frame of another site makes.
        let user: Retained<AnyObject> = msg_send![allocated, initWithSource: &*ns(source), injectionTime: 0isize, forMainFrameOnly: Bool::YES, inContentWorld: &*world];
        let _: () = msg_send![&*controller, addUserScript: &*user];
        // And into the document that is there now: the page that the person is looking at is the one that a record is asked for.
        let _: () = msg_send![web, evaluateJavaScript: &*ns(source), inFrame: None::<&AnyObject>, inContentWorld: &*world, completionHandler: None::<&DynBlock<dyn Fn(*mut AnyObject, *mut AnyObject)>>];
    }
    true
}

fn ns(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}

/// The words of an `NSString`.
fn text_of(object: &AnyObject) -> String {
    // SAFETY: every object that is read here is an `NSString` (the callers read `absoluteString`, `title`, `domain` and the like).
    let bytes: *const c_char = unsafe { msg_send![object, UTF8String] };
    if bytes.is_null() {
        return String::new();
    }
    // SAFETY: `UTF8String` is a NUL-ended string that lives as long as the object.
    unsafe { CStr::from_ptr(bytes) }.to_string_lossy().into_owned()
}

fn responds(object: &AnyObject, selector: Sel) -> bool {
    // SAFETY: `respondsToSelector:` is NSObject's own.
    let yes: Bool = unsafe { msg_send![object, respondsToSelector: selector] };
    yes.as_bool()
}

/// The colour that a web view shows under its page (`underPageBackgroundColor`, macOS 12 and later): what is seen before the page has painted, and past the edge of a page that is
/// dragged beyond its end. Four bytes of sRGB; a system that does not answer to the setter keeps the view's own colour, and a page that paints a background covers this one.
fn under_page(web: &AnyObject, rgba: [u8; 4]) {
    if !responds(web, sel!(setUnderPageBackgroundColor:)) {
        return;
    }
    let Ok(colours) = class(c"NSColor") else { return };
    let part = |byte: u8| f64::from(byte) / 255.0;
    // SAFETY: `colorWithSRGBRed:green:blue:alpha:` is a class method of AppKit that answers a colour, and the view was just asked whether it answers to the setter.
    unsafe {
        let colour: Option<Retained<AnyObject>> = msg_send![colours, colorWithSRGBRed: part(rgba[0]), green: part(rgba[1]), blue: part(rgba[2]), alpha: part(rgba[3])];
        if let Some(colour) = colour {
            let _: () = msg_send![web, setUnderPageBackgroundColor: &*colour];
        }
    }
}

/// The address that an `NSURL` is (nothing for no URL).
fn address_of(url: Option<&AnyObject>) -> String {
    let Some(url) = url else { return String::new() };
    // SAFETY: the object is an `NSURL`.
    let text: Option<Retained<AnyObject>> = unsafe { msg_send![url, absoluteString] };
    text.as_deref().map(text_of).unwrap_or_default()
}

fn request_address(request: &AnyObject) -> String {
    // SAFETY: the object is an `NSURLRequest`.
    let url: Option<Retained<AnyObject>> = unsafe { msg_send![request, URL] };
    address_of(url.as_deref())
}

fn url_of(address: &str) -> Option<Retained<AnyObject>> {
    let nsurl = class(c"NSURL").ok()?;
    // SAFETY: `URLWithString:` is given a string and answers a URL or nothing.
    unsafe { msg_send![nsurl, URLWithString: &*ns(address)] }
}

fn request_of(address: &str) -> Option<Retained<AnyObject>> {
    let url = url_of(address)?;
    let nsrequest = class(c"NSURLRequest").ok()?;
    // SAFETY: `requestWithURL:` is given a URL.
    unsafe { msg_send![nsrequest, requestWithURL: &*url] }
}

/// The window's own view: the one that GPUI draws in and types through (`GPUIView`), taken from the window's handle. It is where the keyboard is given back to.
fn view_of(window: &Window) -> Option<Retained<AnyObject>> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return None };
    // SAFETY: GPUI's handle points at the window's live NSView and this runs on the main thread; it is retained so that it outlives any order of drops.
    unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<AnyObject>()) }
}

/// The window that a view is in, if it is in one.
fn window_of(view: &AnyObject) -> Option<Retained<AnyObject>> {
    // SAFETY: `window` is the view's own.
    unsafe { msg_send![view, window] }
}

/// The window that a page's dialog stands on: the one the page's view is in while the page is shown. A tab that is not in front is hidden (its view is not taken out), and a view
/// that is in no window has nothing to put a sheet on: the page of either is answered at once, as a cancel.
fn sheet_parent(view: &AnyObject) -> Option<Retained<AnyObject>> {
    let window = window_of(view)?;
    // SAFETY: `isHiddenOrHasHiddenAncestor` is the view's own.
    let hidden: Bool = unsafe { msg_send![view, isHiddenOrHasHiddenAncestor] };
    (!hidden.as_bool()).then_some(window)
}

/// The host of the frame that asked, as a sheet is titled by it. Nothing for a page that has none (a page made of the browser's own text).
fn asking_host(frame: &AnyObject) -> String {
    // SAFETY: the object is a `WKFrameInfo`; `securityOrigin` is its own and `host` is the origin's.
    let origin: Option<Retained<AnyObject>> = unsafe { msg_send![frame, securityOrigin] };
    let host: Option<Retained<AnyObject>> = origin.as_deref().and_then(|origin| unsafe { msg_send![origin, host] });
    host.as_deref().map(text_of).unwrap_or_default()
}

/// How wide a line of a sheet is, how tall, and the room between two of them.
const LINE_WIDTH: f64 = 300.0;
const LINE_HEIGHT: f64 = 24.0;
const LINE_GAP: f64 = 8.0;

/// A line to type in, as wide as the words of a sheet, that starts as `line` says: what a page's `prompt` is answered in, and the name and the password of a site (the password's line shows
/// dots, as `NSSecureTextField` does).
fn text_field(line: &Line) -> Option<Retained<AnyObject>> {
    let nstextfield = class(if line.secret { c"NSSecureTextField" } else { c"NSTextField" }).ok()?;
    // SAFETY: `alloc` and `initWithFrame:` are NSTextField's own (a secure field is one), given a frame; `setStringValue:` and `setPlaceholderString:` are given strings.
    unsafe {
        let allocated: Allocated<AnyObject> = msg_send![nstextfield, alloc];
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(LINE_WIDTH, LINE_HEIGHT));
        let field: Retained<AnyObject> = msg_send![allocated, initWithFrame: frame];
        let _: () = msg_send![&*field, setStringValue: &*ns(&line.start)];
        if !line.hint.is_empty() {
            let _: () = msg_send![&*field, setPlaceholderString: &*ns(&line.hint)];
        }
        Some(field)
    }
}

/// The lines of a sheet, made: what the sheet carries under its words (`accessoryView`), and each field in the order of the lines. A single line is carried as it is; more are stood one over
/// the other in a view of their own, the first highest, and Tab goes from each to the next. None where there is no line, or the system made none.
fn lines_of(lines: &[Line]) -> Option<(Retained<AnyObject>, Vec<Retained<AnyObject>>)> {
    let fields = lines.iter().map(text_field).collect::<Option<Vec<_>>>()?;
    if fields.is_empty() {
        return None;
    }
    if fields.len() == 1 {
        return Some((fields[0].clone(), fields));
    }
    let nsview = class(c"NSView").ok()?;
    let height = LINE_HEIGHT * fields.len() as f64 + LINE_GAP * (fields.len() - 1) as f64;
    // SAFETY: `alloc`, `initWithFrame:`, `setFrameOrigin:`, `addSubview:` and `setNextKeyView:` are the views' own, given a frame, a point and views, on the main thread.
    unsafe {
        let allocated: Allocated<AnyObject> = msg_send![nsview, alloc];
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(LINE_WIDTH, height));
        let stack: Retained<AnyObject> = msg_send![allocated, initWithFrame: frame];
        for (index, field) in fields.iter().enumerate() {
            // A view's origin is its lower left corner, so the first line is the highest.
            let low = height - LINE_HEIGHT - index as f64 * (LINE_HEIGHT + LINE_GAP);
            let _: () = msg_send![&**field, setFrameOrigin: NSPoint::new(0.0, low)];
            let _: () = msg_send![&*stack, addSubview: &**field];
            if let Some(next) = fields.get(index + 1) {
                let _: () = msg_send![&**field, setNextKeyView: &**next];
            }
        }
        Some((stack, fields))
    }
}

/// What a text field holds.
fn typed_in(field: &AnyObject) -> String {
    // SAFETY: `stringValue` is the field's own and answers an `NSString`.
    let value: Option<Retained<AnyObject>> = unsafe { msg_send![field, stringValue] };
    value.as_deref().map(text_of).unwrap_or_default()
}

/// Who asks in a challenge, and how.
struct Site {
    host: String,
    method: Method,
    /// What the site calls the place that it asks a password for (its realm): its own text, for `dialogs::sign_in` to clean. Empty where it says none.
    realm: String,
    port: isize,
    /// The challenge is a proxy's.
    proxy: bool,
}

impl Site {
    fn of(challenge: &AnyObject) -> Option<Site> {
        // SAFETY: the object is an `NSURLAuthenticationChallenge`; `protectionSpace` is its own, and the host, the method and the realm are strings (or nothing) that the space answers.
        unsafe {
            let space: Option<Retained<AnyObject>> = msg_send![challenge, protectionSpace];
            let space = space?;
            let host: Option<Retained<AnyObject>> = msg_send![&*space, host];
            let method: Option<Retained<AnyObject>> = msg_send![&*space, authenticationMethod];
            let realm: Option<Retained<AnyObject>> = msg_send![&*space, realm];
            let port: isize = msg_send![&*space, port];
            let proxy: Bool = msg_send![&*space, isProxy];
            Some(Site {
                host: host.as_deref().map(text_of).unwrap_or_default(),
                method: Method::of(&method.as_deref().map(text_of).unwrap_or_default()),
                realm: realm.as_deref().map(text_of).unwrap_or_default(),
                port,
                proxy: proxy.as_bool(),
            })
        }
    }
}

/// The credential for the name and password that a person typed for a site, which the system keeps for this run (`FOR_THE_RUN`) and no longer.
fn password_credential(name: &str, password: &str) -> Option<Retained<AnyObject>> {
    let credentials = class(c"NSURLCredential").ok()?;
    // SAFETY: `credentialWithUser:password:persistence:` is a class method of `NSURLCredential`, given two strings and a persistence, and answers a credential.
    unsafe { msg_send![credentials, credentialWithUser: &*ns(name), password: &*ns(password), persistence: FOR_THE_RUN] }
}

/// The certificate that a challenge shows, as the Security framework holds it (a `SecTrustRef`); null where the challenge shows none. It lives as long as the challenge does.
fn server_trust(challenge: &AnyObject) -> *mut c_void {
    // SAFETY: `protectionSpace` is the challenge's own and `serverTrust` is the space's, which answers a `SecTrustRef` or nothing.
    unsafe {
        let space: Option<Retained<AnyObject>> = msg_send![challenge, protectionSpace];
        match space {
            Some(space) => msg_send![&*space, serverTrust],
            None => null_mut(),
        }
    }
}

// What the system says of a certificate that a server showed: the check that the Security framework makes of it, which is the Mac's own and always there.
#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    /// Whether the chain of `trust` is good for what it was made for (`SecTrustEvaluateWithError`, macOS 10.14). The error that it may give is not wanted, so none is asked for.
    fn SecTrustEvaluateWithError(trust: *mut c_void, error: *mut *mut c_void) -> bool;
}

/// Whether the system finds the certificate of a challenge wrong. A challenge that shows none, and one that checks out, are not.
fn certificate_fails(challenge: &AnyObject) -> bool {
    let trust = server_trust(challenge);
    // SAFETY: the trust is the challenge's own `SecTrustRef`, which is not asked for when it is null.
    !trust.is_null() && !unsafe { SecTrustEvaluateWithError(trust, null_mut()) }
}

/// The credential that makes the system take the certificate of a challenge for good, for this connection and no longer.
fn trust_credential(challenge: &AnyObject) -> Option<Retained<AnyObject>> {
    let trust = server_trust(challenge);
    if trust.is_null() {
        return None;
    }
    let credentials = class(c"NSURLCredential").ok()?;
    // SAFETY: `credentialForTrust:` is a class method of `NSURLCredential`, given the `SecTrustRef` of a challenge, and answers a credential.
    unsafe { msg_send![credentials, credentialForTrust: trust] }
}

/// What the first responder of a window is, as far as the pages are concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Responder {
    /// None, or the window itself: a letter reaches nothing.
    Nobody,
    /// A view in the pages' container; `hidden` when it, or a view above it, is hidden.
    InPages { hidden: bool },
    /// Any other responder: the window's own view, a layer of the window, a view that is not ours.
    Elsewhere,
}

impl Responder {
    fn holder(self) -> Holder {
        match self {
            Responder::Nobody | Responder::InPages { hidden: true } => Holder::Nobody,
            Responder::InPages { hidden: false } => Holder::Page,
            Responder::Elsewhere => Holder::Window,
        }
    }
}

/// What the first responder of `window` is. `container` is the pages' container, when there is one to tell a page's view by.
fn responder_in(window: &AnyObject, container: Option<&AnyObject>) -> Responder {
    // SAFETY: the window's first responder is asked on the main thread; of what it answers, only the messages that every responder understands are sent, and the two that are a
    // view's own only after it was found to be one.
    unsafe {
        let responder: Option<Retained<AnyObject>> = msg_send![window, firstResponder];
        let Some(responder) = responder else { return Responder::Nobody };
        if std::ptr::eq(Retained::as_ptr(&responder), window as *const AnyObject) {
            return Responder::Nobody;
        }
        let (Ok(view_class), Some(container)) = (class(c"NSView"), container) else { return Responder::Elsewhere };
        let is_view: Bool = msg_send![&*responder, isKindOfClass: view_class];
        if !is_view.as_bool() {
            return Responder::Elsewhere;
        }
        let inside: Bool = msg_send![&*responder, isDescendantOf: container];
        if !inside.as_bool() {
            return Responder::Elsewhere;
        }
        let hidden: Bool = msg_send![&*responder, isHiddenOrHasHiddenAncestor];
        Responder::InPages { hidden: hidden.as_bool() }
    }
}

/// Whether the first responder of `window` is `view`, or a view inside it.
fn keyboard_is_in(window: &AnyObject, view: &AnyObject) -> bool {
    // SAFETY: as `responder_in`: the window's first responder is asked, and `isDescendantOf:` only of a view.
    unsafe {
        let responder: Option<Retained<AnyObject>> = msg_send![window, firstResponder];
        let (Some(responder), Ok(view_class)) = (responder, class(c"NSView")) else { return false };
        let is_view: Bool = msg_send![&*responder, isKindOfClass: view_class];
        if !is_view.as_bool() {
            return false;
        }
        let inside: Bool = msg_send![&*responder, isDescendantOf: view];
        inside.as_bool()
    }
}

/// `view` becomes the window's first responder.
fn make_first(window: &AnyObject, view: &AnyObject) {
    // SAFETY: `makeFirstResponder:` is the window's own, asked on the main thread; whether the view took it is seen by the next look at the first responder.
    let _: Bool = unsafe { msg_send![window, makeFirstResponder: view] };
}

/// Who has the keyboard of `window`, for a window that has no pages: nobody when the window itself has it.
pub fn holder_of(window: &Window) -> Holder {
    let Some(own) = view_of(window) else { return Holder::Window };
    window_of(&own).map_or(Holder::Window, |native| responder_in(&native, None).holder())
}

/// The keyboard of `window` goes to the window's own view, if nobody has it.
pub fn give_back(window: &Window) {
    let Some(own) = view_of(window) else { return };
    let Some(native) = window_of(&own) else { return };
    if responder_in(&native, None).holder() == Holder::Nobody {
        make_first(&native, &own);
    }
}

/// The class of an object, as the runtime names it.
fn class_name(object: &AnyObject) -> String {
    object.class().name().to_string_lossy().into_owned()
}

/// Whether a window is one of GPUI's own (`GPUIWindow`, `GPUIPanel`).
fn is_gpui(window: &AnyObject) -> bool {
    class_name(window).starts_with("GPUI")
}

/// The first of the app's own windows (a `GPUIWindow` before a panel), for when the system names no key or main window.
fn first_gpui_window(app: &AnyObject) -> Option<Retained<AnyObject>> {
    // SAFETY: `windows` is an array of the app's windows, read by `count` and `objectAtIndex:` on the main thread.
    unsafe {
        let windows: Option<Retained<AnyObject>> = msg_send![app, windows];
        let windows = windows?;
        let count: usize = msg_send![&*windows, count];
        let find = |wanted: &str| {
            (0..count).find_map(|index| {
                let window: Option<Retained<AnyObject>> = msg_send![&*windows, objectAtIndex: index];
                window.filter(|window| class_name(window) == wanted)
            })
        };
        find("GPUIWindow").or_else(|| find("GPUIPanel"))
    }
}

/// Whether a responder is a view of a page of the Browser: it, or a view above it, is a web view.
fn in_web_view(responder: &AnyObject) -> bool {
    let (Ok(web), Ok(view_class)) = (class(c"WKWebView"), class(c"NSView")) else { return false };
    // SAFETY: `isKindOfClass:` and `superview` are asked of views only (the first is checked), and the chain of parents is read to its top, which is at most a few dozen deep.
    unsafe {
        let is_view: Bool = msg_send![responder, isKindOfClass: view_class];
        if !is_view.as_bool() {
            return false;
        }
        let mut at: Option<Retained<AnyObject>> = Retained::retain(responder as *const AnyObject as *mut AnyObject);
        for _ in 0..64 {
            let Some(view) = at else { return false };
            let is_web: Bool = msg_send![&*view, isKindOfClass: web];
            if is_web.as_bool() {
                return true;
            }
            at = msg_send![&*view, superview];
        }
        false
    }
}

/// Whether a responder holds marked text. Not asked of GPUI's own views: they answer through the window's update, which is in progress while the door answers.
fn marked_text_of(responder: &AnyObject) -> Option<bool> {
    if is_gpui(responder) || !responds(responder, sel!(hasMarkedText)) {
        return None;
    }
    // SAFETY: the responder answers `hasMarkedText`, which was just asked.
    let marked: Bool = unsafe { msg_send![responder, hasMarkedText] };
    Some(marked.as_bool())
}

/// What the system says of the keyboard of the app's window, for the door's `focus json`.
pub fn keyboard_facts() -> Option<KeyFacts> {
    let app_class = class(c"NSApplication").ok()?;
    // SAFETY: plain reads of the app and its windows on the main thread, where the door answers.
    unsafe {
        let app: Retained<AnyObject> = msg_send![app_class, sharedApplication];
        let active: Bool = msg_send![&*app, isActive];
        let key: Option<Retained<AnyObject>> = msg_send![&*app, keyWindow];
        let key = key.filter(|window| is_gpui(window));
        let main: Option<Retained<AnyObject>> = msg_send![&*app, mainWindow];
        let window = key.clone().or_else(|| main.filter(|window| is_gpui(window))).or_else(|| first_gpui_window(&app));
        let none = || "none".to_string();
        let Some(window) = window else {
            return Some(KeyFacts { app_active: active.as_bool(), key_window: false, window: none(), first_responder: none(), in_page: false, marked_text: None });
        };
        let responder: Option<Retained<AnyObject>> = msg_send![&*window, firstResponder];
        Some(KeyFacts {
            app_active: active.as_bool(),
            key_window: key.is_some(),
            window: class_name(&window),
            first_responder: responder.as_deref().map_or_else(none, class_name),
            in_page: responder.as_deref().is_some_and(in_web_view),
            marked_text: responder.as_deref().and_then(marked_text_of),
        })
    }
}

/// What was last told of a page, so that a change is told once.
#[derive(Default)]
struct Last {
    url: String,
    title: String,
    loading: bool,
    back: bool,
    forward: bool,
    /// The last load failed and none has begun since: the address that is told is the one that failed (`failed`), not what the web view says of its own page, which is blank after
    /// a first load that failed and still the old page after a later one.
    failed: bool,
}

/// A sheet that a page's dialog put on the window, kept so that it can be ended with the page: the window it stands on, and the sheet's own window (an alert's panel, or the file panel).
struct Sheet {
    parent: Retained<AnyObject>,
    sheet: Retained<AnyObject>,
}

struct Wires {
    events: Arc<Events>,
    tab: TabId,
    last: RefCell<Last>,
    /// The sheets of this page's dialogs that stand on the window now. Shared with the end of each sheet, which may come after the wire itself is gone.
    sheets: Rc<RefCell<Vec<Sheet>>>,
    /// The servers of this computer itself (host and port) whose certificate the person said to go on to in this tab, so that the next connection of the same page does not ask again. In
    /// memory only, and gone with the tab. Shared with the end of the sheet, as `sheets` is.
    trusted: Rc<RefCell<Vec<String>>>,
    /// The servers of this computer itself that the person said No to a moment ago (`challenge::Refusals`), so that the second question that WebKit puts for one load is not a second sheet.
    /// Emptied when the load ends (`failed`). Shared with the end of the sheet, as `trusted` is.
    refused: Rc<RefCell<challenge::Refusals>>,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements and `Wire` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "CursioPageWire"]
    #[ivars = Wires]
    struct Wire;

    unsafe impl NSObjectProtocol for Wire {}

    impl Wire {
        /// A watched key of the web view changed (key-value observing).
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observed(&self, _key: Option<&NSString>, view: Option<&AnyObject>, _change: Option<&AnyObject>, _context: *mut c_void) {
            if let Some(view) = view {
                self.read(view);
            }
        }

        /// A navigation is about to begin: the model says whether the page may go there (`model::navigation`).
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn action(&self, _view: &AnyObject, action: &AnyObject, decision: &DynBlock<dyn Fn(isize)>) {
            decision.call((self.decide(action),));
        }

        /// The answer to a navigation is here: a file that the page would not show is a download, and downloads are refused.
        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        fn response(&self, _view: &AnyObject, response: &AnyObject, decision: &DynBlock<dyn Fn(isize)>) {
            decision.call((self.judge(response),));
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn failed_to_begin(&self, _view: &AnyObject, _navigation: Option<&AnyObject>, error: &AnyObject) {
            self.failed(error);
        }

        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn failed_to_end(&self, _view: &AnyObject, _navigation: Option<&AnyObject>, error: &AnyObject) {
            self.failed(error);
        }

        /// The process that draws the page ended: the page is loaded again, and the window says so.
        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn terminated(&self, view: &AnyObject) {
            // SAFETY: `reload` is the web view's own; its answer is the navigation, which is not needed.
            let _: Option<Retained<AnyObject>> = unsafe { msg_send![view, reload] };
            self.ivars().events.push(Event::Crashed { tab: self.ivars().tab });
        }

        /// A page asked for a window (a link with a target, `window.open`): a new tab of the window has it, and the web view makes none.
        #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        fn new_window(&self, _view: &AnyObject, _configuration: &AnyObject, action: &AnyObject, _features: &AnyObject) -> Option<Retained<AnyObject>> {
            // SAFETY: the action is a `WKNavigationAction`.
            let request: Option<Retained<AnyObject>> = unsafe { msg_send![action, request] };
            let address = request.as_deref().map(request_address).unwrap_or_default();
            if let Navigation::NewTab(url) = model::navigation(&address, Place::NewWindow) {
                self.ivars().events.push(Event::NewTab { from: self.ivars().tab, url });
            } else if let Some(what) = model::window_refusal(&address, true) {
                // The web view asks only for a window that a press brought (it blocks the rest itself and tells nobody), so the one thing to say is that the address is no page of the web.
                self.ivars().events.push(Event::Refused { tab: self.ivars().tab, what });
            }
            None
        }

        /// The page called `alert`: a sheet of the window says it, and the page goes on when the person has pressed OK. Nothing is blocked: the sheet is the window's and the page waits.
        #[unsafe(method(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn alert(&self, view: &AnyObject, message: &NSString, frame: &AnyObject, done: &DynBlock<dyn Fn()>) {
            let done = done.copy();
            let words = dialogs::sheet(Kind::Alert, &asking_host(frame), &message.to_string());
            self.ask(sheet_parent(view), &words, &[], move |_, _| done.call(()));
        }

        /// The page called `confirm`: OK says yes, and Cancel (or a sheet that was ended some other way) says no.
        #[unsafe(method(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn confirm(&self, view: &AnyObject, message: &NSString, frame: &AnyObject, done: &DynBlock<dyn Fn(Bool)>) {
            let done = done.copy();
            let words = dialogs::sheet(Kind::Confirm, &asking_host(frame), &message.to_string());
            self.ask(sheet_parent(view), &words, &[], move |response, _| done.call((Bool::new(dialogs::said_yes(response)),)));
        }

        /// The page called `prompt`: a sheet with a line that starts with what the page offered. OK gives the page what was typed, and Cancel gives it `null`.
        #[unsafe(method(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:))]
        fn prompt(&self, view: &AnyObject, question: &NSString, offered: Option<&NSString>, frame: &AnyObject, done: &DynBlock<dyn Fn(*mut AnyObject)>) {
            let done = done.copy();
            let words = dialogs::sheet(Kind::Prompt, &asking_host(frame), &question.to_string());
            let line = dialogs::prompt_line(&offered.map(|offered| offered.to_string()).unwrap_or_default());
            self.ask(sheet_parent(view), &words, &[line], move |response, typed| match dialogs::prompt_answer(response, typed.into_iter().next().unwrap_or_default()) {
                Some(answer) => {
                    let answer = ns(&answer);
                    done.call((Retained::as_ptr(&answer) as *mut AnyObject,));
                }
                None => done.call((null_mut(),)),
            });
        }

        /// A page asked for files (`<input type=file>`): a file panel stands on the window, with many files when the page says so, and the page is given none when the person cancels.
        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        fn open_panel(&self, view: &AnyObject, parameters: &AnyObject, _frame: &AnyObject, done: &DynBlock<dyn Fn(*mut AnyObject)>) {
            let done = done.copy();
            // SAFETY: the object is a `WKOpenPanelParameters`; both are BOOLs of its own (`allowsDirectories` is there from macOS 10.14).
            let (many, folders): (Bool, Bool) = unsafe { (msg_send![parameters, allowsMultipleSelection], msg_send![parameters, allowsDirectories]) };
            self.choose(sheet_parent(view), many.as_bool(), folders.as_bool(), move |urls| {
                done.call((urls.as_deref().map_or(null_mut(), |urls| urls as *const AnyObject as *mut AnyObject),));
            });
        }

        /// A site asks the web view to prove who it is, or shows a certificate that the system cannot check. `challenge.rs` says what each gets: a name and a password are asked of the person in a
        /// sheet and are not written down, a certificate of a server on this computer itself can be gone on from, and the system answers all else as it did before this delegate answered.
        #[unsafe(method(webView:didReceiveAuthenticationChallenge:completionHandler:))]
        fn challenged(&self, view: &AnyObject, challenge: &AnyObject, done: &DynBlock<dyn Fn(isize, *mut AnyObject)>) {
            self.meet(view, challenge, done.copy());
        }

        /// What the script of the pick said.
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn said(&self, _controller: &AnyObject, message: &AnyObject) {
            // SAFETY: the message is a `WKScriptMessage`; its body is a property list, and only a string is read.
            let body: Option<Retained<AnyObject>> = unsafe { msg_send![message, body] };
            let (Some(body), Ok(string)) = (body, class(c"NSString")) else { return };
            // SAFETY: `isKindOfClass:` is NSObject's own.
            let is_string: Bool = unsafe { msg_send![&*body, isKindOfClass: string] };
            if is_string.as_bool() {
                self.ivars().events.push(Event::Script { tab: self.ivars().tab, json: text_of(&body) });
            }
        }
    }
);

impl Wire {
    fn new(events: Arc<Events>, tab: TabId) -> Retained<Wire> {
        let this = Wire::alloc().set_ivars(Wires { events, tab, last: RefCell::new(Last::default()), sheets: Rc::default(), trusted: Rc::default(), refused: Rc::default() });
        // SAFETY: `NSObject`'s `init` is its designated initializer.
        unsafe { msg_send![super(this), init] }
    }

    fn push(&self, change: Change) {
        self.ivars().events.push(Event::Page { tab: self.ivars().tab, change });
    }

    /// What a page's dialog is shown in: a sheet of `parent` that says `words`, with the `lines` to type in (none for an alert or a question). `answered` is told which button ended it and
    /// what each line holds. Nothing is blocked (the sheet is the window's, and the page waits for it), and a page is answered exactly once: also at once, as a cancel, where there
    /// is no window to stand on, because a page that is never answered stays stopped for good.
    fn ask(&self, parent: Option<Retained<AnyObject>>, words: &Words, lines: &[Line], answered: impl Fn(isize, Vec<String>) + 'static) {
        let answered: Rc<dyn Fn(isize, Vec<String>)> = Rc::new(answered);
        let shown = parent.is_some_and(|parent| self.begin_alert(&parent, words, lines, answered.clone()));
        if !shown {
            answered(NO_ANSWER, Vec::new());
        }
    }

    /// The same for a page's file chooser: `chosen` is given the files that were taken, and nothing when the person cancelled or there is no window to stand on.
    fn choose(&self, parent: Option<Retained<AnyObject>>, many: bool, folders: bool, chosen: impl Fn(Option<Retained<AnyObject>>) + 'static) {
        let chosen: Rc<dyn Fn(Option<Retained<AnyObject>>)> = Rc::new(chosen);
        let shown = parent.is_some_and(|parent| self.begin_panel(&parent, many, folders, chosen.clone()));
        if !shown {
            chosen(None);
        }
    }

    /// Puts the alert on `parent`. False when the system made none.
    fn begin_alert(&self, parent: &Retained<AnyObject>, words: &Words, lines: &[Line], answered: Rc<dyn Fn(isize, Vec<String>)>) -> bool {
        let Ok(nsalert) = class(c"NSAlert") else { return false };
        // SAFETY: `new` is NSObject's own and the messages are NSAlert's, NSWindow's and NSTextField's, given strings, views and a block (which the alert copies), on the main thread
        // where WebKit calls its delegate.
        unsafe {
            let Some(alert): Option<Retained<AnyObject>> = msg_send![nsalert, new] else { return false };
            let _: () = msg_send![&*alert, setMessageText: &*ns(&words.title)];
            let _: () = msg_send![&*alert, setInformativeText: &*ns(&words.message)];
            for button in &words.buttons {
                let _: Option<Retained<AnyObject>> = msg_send![&*alert, addButtonWithTitle: &*ns(button)];
            }
            let made = lines_of(lines);
            if let Some((accessory, _)) = &made {
                let _: () = msg_send![&*alert, setAccessoryView: &**accessory];
            }
            let Some(window): Option<Retained<AnyObject>> = msg_send![&*alert, window] else { return false };
            let fields = made.map(|(_, fields)| fields).unwrap_or_default();
            if let Some(first) = fields.first() {
                let _: () = msg_send![&*window, setInitialFirstResponder: &**first];
            }
            let key = Retained::as_ptr(&window) as usize;
            let kept = self.ivars().sheets.clone();
            let spent = Cell::new(false);
            let done = RcBlock::new(move |response: isize| {
                if spent.replace(true) {
                    return;
                }
                kept.borrow_mut().retain(|sheet| Retained::as_ptr(&sheet.sheet) as usize != key);
                answered(response, fields.iter().map(|field| typed_in(field)).collect());
            });
            self.ivars().sheets.borrow_mut().push(Sheet { parent: parent.clone(), sheet: window.clone() });
            let _: () = msg_send![&*alert, beginSheetModalForWindow: &**parent, completionHandler: &*done];
        }
        true
    }

    /// Answers a site's challenge, exactly once, by what `challenge::reply` says of the host and the method: the system's way, a sheet that asks for a name and a password, or a sheet that
    /// offers to go on to a server of this computer itself whose certificate the system finds wrong. Where no sheet can be shown, or it is ended from outside, the system's way is the answer.
    fn meet(&self, view: &AnyObject, challenge: &AnyObject, done: RcBlock<dyn Fn(isize, *mut AnyObject)>) {
        let systems = |done: &RcBlock<dyn Fn(isize, *mut AnyObject)>| done.call((DEFAULT_HANDLING, null_mut()));
        let Some(site) = Site::of(challenge) else { return systems(&done) };
        // A proxy's challenge is the system's, whatever it asks: it is not the site that the person went to.
        let reply = if site.proxy { Reply::Default } else { challenge::reply(&site.host, site.method) };
        match reply {
            Reply::Default => systems(&done),
            Reply::Ask => {
                let words = dialogs::sign_in(&site.host, &site.realm);
                self.ask(sheet_parent(view), &words, &dialogs::sign_in_lines(), move |response, typed| {
                    match dialogs::sign_in_answer(response, &typed).and_then(|(name, password)| password_credential(&name, &password)) {
                        Some(credential) => done.call((USE_CREDENTIAL, Retained::as_ptr(&credential) as *mut AnyObject)),
                        None => done.call((DEFAULT_HANDLING, null_mut())),
                    }
                });
            }
            Reply::TrustLoopback => {
                // SAFETY: `challenge` is the object that WebKit gave this call; one more hold of it lasts as long as the sheet does, which may be longer than the call.
                let kept = unsafe { Retained::retain(challenge as *const AnyObject as *mut AnyObject) };
                // Only a certificate that the system finds wrong is asked about: one that checks out is as good here as for any other host.
                let Some(kept) = kept.filter(|kept| certificate_fails(kept)) else { return systems(&done) };
                let server = format!("{}:{}", site.host.to_ascii_lowercase(), site.port);
                if self.ivars().trusted.borrow().contains(&server) {
                    return match trust_credential(&kept) {
                        Some(credential) => done.call((USE_CREDENTIAL, Retained::as_ptr(&credential) as *mut AnyObject)),
                        None => systems(&done),
                    };
                }
                // The person said No to this server a moment ago: the load that is asking again is the one that was refused, and it ends the system's way without a second sheet.
                if self.ivars().refused.borrow_mut().holds(&server, Instant::now()) {
                    return systems(&done);
                }
                let (words, trusted, refused) = (dialogs::certificate(&site.host), self.ivars().trusted.clone(), self.ivars().refused.clone());
                self.ask(sheet_parent(view), &words, &[], move |response, _| {
                    let said_yes = dialogs::said_yes(response);
                    match said_yes.then(|| trust_credential(&kept)).flatten() {
                        Some(credential) => {
                            trusted.borrow_mut().push(server.clone());
                            done.call((USE_CREDENTIAL, Retained::as_ptr(&credential) as *mut AnyObject))
                        }
                        None => {
                            if !said_yes {
                                refused.borrow_mut().say_no(&server, Instant::now());
                            }
                            done.call((DEFAULT_HANDLING, null_mut()))
                        }
                    }
                });
            }
        }
    }

    /// Puts the file panel on `parent`. False when the system made none.
    fn begin_panel(&self, parent: &Retained<AnyObject>, many: bool, folders: bool, chosen: Rc<dyn Fn(Option<Retained<AnyObject>>)>) -> bool {
        let Ok(nsopenpanel) = class(c"NSOpenPanel") else { return false };
        // SAFETY: `openPanel` answers a panel; the setters take a BOOL, and `beginSheetModalForWindow:completionHandler:` a window and a block, which it copies; on the main thread.
        unsafe {
            let Some(panel): Option<Retained<AnyObject>> = msg_send![nsopenpanel, openPanel] else { return false };
            let _: () = msg_send![&*panel, setAllowsMultipleSelection: Bool::new(many)];
            let _: () = msg_send![&*panel, setCanChooseDirectories: Bool::new(folders)];
            let _: () = msg_send![&*panel, setCanChooseFiles: Bool::YES];
            let key = Retained::as_ptr(&panel) as usize;
            let kept = self.ivars().sheets.clone();
            let spent = Cell::new(false);
            let taken = panel.clone();
            let done = RcBlock::new(move |response: isize| {
                if spent.replace(true) {
                    return;
                }
                kept.borrow_mut().retain(|sheet| Retained::as_ptr(&sheet.sheet) as usize != key);
                let urls: Option<Retained<AnyObject>> = if dialogs::chose_files(response) { msg_send![&*taken, URLs] } else { None };
                chosen(urls);
            });
            self.ivars().sheets.borrow_mut().push(Sheet { parent: parent.clone(), sheet: panel.clone() });
            let _: () = msg_send![&*panel, beginSheetModalForWindow: &**parent, completionHandler: &*done];
        }
        true
    }

    /// Ends the sheets that this page's dialogs put on the window (the tab was closed, or the window is going): each page that waited is answered as if the person had cancelled.
    fn end_sheets(&self) {
        let kept: Vec<Sheet> = self.ivars().sheets.borrow_mut().drain(..).collect();
        for Sheet { parent, sheet } in kept {
            // SAFETY: `endSheet:returnCode:` is the window's own, given the sheet's window and a code; the sheet's completion block runs.
            let _: () = unsafe { msg_send![&*parent, endSheet: &*sheet, returnCode: NO_ANSWER] };
        }
    }

    /// Reads what a web view is and tells what changed since the last time.
    fn read(&self, view: &AnyObject) {
        // SAFETY: the object is a `WKWebView`; these are its own properties.
        let (url, title, loading, back, forward) = unsafe {
            let url: Option<Retained<AnyObject>> = msg_send![view, URL];
            let title: Option<Retained<AnyObject>> = msg_send![view, title];
            let loading: Bool = msg_send![view, isLoading];
            let back: Bool = msg_send![view, canGoBack];
            let forward: Bool = msg_send![view, canGoForward];
            (address_of(url.as_deref()), title.as_deref().map(text_of).unwrap_or_default(), loading.as_bool(), back.as_bool(), forward.as_bool())
        };
        let mut told = Vec::new();
        {
            let mut last = self.ivars().last.borrow_mut();
            // A load begins: the failure of the one before is over, and what the web view says of its page counts again.
            if loading {
                last.failed = false;
            }
            if url != last.url && !last.failed {
                last.url = url.clone();
                told.push(Change::Url(url));
            }
            if title != last.title {
                last.title = title.clone();
                told.push(Change::Title(title));
            }
            if loading != last.loading {
                last.loading = loading;
                told.push(Change::Loading(loading));
            }
            if back != last.back || forward != last.forward {
                last.back = back;
                last.forward = forward;
                told.push(Change::History { back, forward });
            }
        }
        for change in told {
            self.push(change);
        }
    }

    /// What is done with a navigation: the model decides by the address and where it is asked; a download is refused here, where the action says so.
    fn decide(&self, action: &AnyObject) -> isize {
        // SAFETY: the action is a `WKNavigationAction`; `targetFrame` is nothing for a new window.
        let (request, frame, download) = unsafe {
            let request: Option<Retained<AnyObject>> = msg_send![action, request];
            let frame: Option<Retained<AnyObject>> = msg_send![action, targetFrame];
            let download = if responds(action, sel!(shouldPerformDownload)) {
                let yes: Bool = msg_send![action, shouldPerformDownload];
                yes.as_bool()
            } else {
                false
            };
            (request, frame, download)
        };
        let address = request.as_deref().map(request_address).unwrap_or_default();
        let place = match &frame {
            None => Place::NewWindow,
            Some(frame) => {
                // SAFETY: the frame is a `WKFrameInfo`.
                let main: Bool = unsafe { msg_send![&**frame, isMainFrame] };
                if main.as_bool() { Place::Main } else { Place::Frame }
            }
        };
        let tab = self.ivars().tab;
        if download {
            self.ivars().events.push(Event::Refused { tab, what: Refusal::Download(file_name(&address)) });
            return CANCEL;
        }
        match model::navigation(&address, place) {
            Navigation::Allow => ALLOW,
            Navigation::NewTab(url) => {
                self.ivars().events.push(Event::NewTab { from: tab, url });
                CANCEL
            }
            Navigation::Cancel => {
                // A frame of a page that goes somewhere that is not the web is not worth a line; the page that the person is on is.
                if place != Place::Frame && !address.is_empty() && address != "about:blank" {
                    self.ivars().events.push(Event::Refused { tab, what: Refusal::Address });
                }
                CANCEL
            }
        }
    }

    /// What is done with the answer to a navigation: shown, or refused as a download (a file that the web view cannot show, or one the server says to save).
    fn judge(&self, response: &AnyObject) -> isize {
        let http_class = class(c"NSHTTPURLResponse").ok();
        // SAFETY: the object is a `WKNavigationResponse`; its `response` is an `NSURLResponse`.
        let (shown, main, attached, name) = unsafe {
            let shown: Bool = msg_send![response, canShowMIMEType];
            let main: Bool = msg_send![response, isForMainFrame];
            let reply: Option<Retained<AnyObject>> = msg_send![response, response];
            let mut attached = false;
            let mut name = String::new();
            if let Some(reply) = reply.as_deref() {
                let http: Bool = http_class.map_or(Bool::NO, |class| msg_send![reply, isKindOfClass: class]);
                if http.as_bool() {
                    let value: Option<Retained<AnyObject>> = msg_send![reply, valueForHTTPHeaderField: &*ns("Content-Disposition")];
                    attached = value.as_deref().map(text_of).is_some_and(|value| value.trim_start().to_ascii_lowercase().starts_with("attachment"));
                }
                let suggested: Option<Retained<AnyObject>> = msg_send![reply, suggestedFilename];
                name = suggested.as_deref().map(text_of).unwrap_or_default();
            }
            (shown.as_bool(), main.as_bool(), attached, name)
        };
        if shown && !attached {
            return ALLOW;
        }
        if main {
            // A file that the server says to save, or one that has a name, is a download; one that has neither is a kind of page that the web view cannot show.
            let what = if attached || !name.is_empty() { Refusal::Download(name) } else { Refusal::Unshowable };
            self.ivars().events.push(Event::Refused { tab: self.ivars().tab, what });
        }
        CANCEL
    }

    /// A page did not load: the window is told which address it was and why, and says it in the page's place (`native_failure`). The reason is one plain sentence (`failure_words`: refused,
    /// timed out, the server's name not found, a certificate, an answer that makes no sense). The address is told here because the web view does not know it: after a first load that failed its own
    /// page is blank, which is how a refused `127.0.0.1:8939` once emptied the field and left `Open a page` behind.
    fn failed(&self, error: &AnyObject) {
        // The load that was refused a certificate is over: a try after this asks again.
        self.ivars().refused.borrow_mut().end_load();
        // SAFETY: the object is an `NSError`.
        let (code, domain, said, failing) = unsafe {
            let code: isize = msg_send![error, code];
            let domain: Option<Retained<AnyObject>> = msg_send![error, domain];
            let said: Option<Retained<AnyObject>> = msg_send![error, localizedDescription];
            let info: Option<Retained<AnyObject>> = msg_send![error, userInfo];
            let failing: Option<Retained<AnyObject>> = info.as_deref().and_then(|info| msg_send![info, objectForKey: &*ns("NSErrorFailingURLStringKey")]);
            (code, domain.as_deref().map(text_of).unwrap_or_default(), said.as_deref().map(text_of).unwrap_or_default(), failing.as_deref().map(text_of).unwrap_or_default())
        };
        // Stopped by the person (-999) or by a decision that said no (WebKit's own 102, "frame load interrupted"): nothing failed.
        if code == -999 || (domain == "WebKitErrorDomain" && code == 102) {
            return;
        }
        let address = if model::allowed_page(&failing) { failing } else { String::new() };
        {
            let mut last = self.ivars().last.borrow_mut();
            last.failed = true;
            if !address.is_empty() && address != last.url {
                last.url = address.clone();
                drop(last);
                self.push(Change::Url(address));
            }
        }
        self.push(Change::Failed(failure_words(&domain, code, &said)));
    }
}

/// What a load that failed says to the person, as ONE plain sentence in the window's language: the words of `io_words` for the failures of the system's network and the same sentences that the
/// PC's browser says for the rest of what the system has a number for (`NSURLErrorDomain`: a name that no server answers for, the secure connection and the site's certificate, the server's
/// answer, a sign-in), so that a failure reads the same on both. What has no words of its own is the FIRST sentence of what the system said (its texts run on, a certificate's goes on to say who
/// the person may be talking to), and where the system said nothing, that the page could not be loaded: a failed page is never left with no words. The number of another domain is not a network
/// failure whatever its value.
fn failure_words(domain: &str, code: isize, said: &str) -> String {
    let own = if domain == "NSURLErrorDomain" { system_words(code) } else { None };
    own.or_else(|| first_sentence(said)).unwrap_or_else(|| tr!("The page could not be loaded").to_string())
}

/// The words for one number of `NSURLErrorDomain` that has some, or none for the rest.
fn system_words(code: isize) -> Option<String> {
    use std::io::{Error, ErrorKind};
    let network = |kind: ErrorKind| crate::io_words::why(&Error::from(kind));
    Some(match code {
        -1004 => network(ErrorKind::ConnectionRefused),
        -1001 => network(ErrorKind::TimedOut),
        -1005 => network(ErrorKind::ConnectionReset),
        -1009 => network(ErrorKind::NetworkUnreachable),
        // A name that no server answers for: `NSURLErrorCannotFindHost` and `NSURLErrorDNSLookupFailed`.
        -1003 | -1006 => tr!("The server's name could not be found").to_string(),
        // `NSURLErrorHTTPTooManyRedirects`.
        -1007 => tr!("The page sent the browser to an address that could not be followed").to_string(),
        // `NSURLErrorBadServerResponse` and the answers that cannot be decoded or parsed.
        -1011 | -1015 | -1016 | -1017 => tr!("The server's answer could not be understood").to_string(),
        // `NSURLErrorUserCancelledAuthentication` and `NSURLErrorUserAuthenticationRequired`.
        -1012 | -1013 => tr!("The server asks for a sign-in that was not given").to_string(),
        // `NSURLErrorAppTransportSecurityRequiresSecureConnection`: a page that is not on https and is not on this computer or its network.
        -1022 => tr!("The page is not on a secure connection").to_string(),
        -1200 => tr!("The secure connection could not be made").to_string(),
        -1201 => tr!("The site's certificate has expired").to_string(),
        // `NSURLErrorServerCertificateUntrusted`, `...HasUnknownRoot` and `...NotYetValid`.
        -1204..=-1202 => tr!("The site's certificate is not valid").to_string(),
        -1205 => tr!("The certificate that was sent to the site has errors").to_string(),
        _ => return None,
    })
}

/// The first sentence of what the system said, with no full stop at its end and no more than a line of it: None where it said nothing.
fn first_sentence(said: &str) -> Option<String> {
    let said = said.trim();
    let ends = |(at, mark): &(usize, char)| matches!(mark, '.' | '!' | '?') && said[at + 1..].starts_with(char::is_whitespace);
    let end = said.char_indices().find(ends).map_or(said.len(), |(at, _)| at);
    let line = crate::graphemes::head(said[..end].trim().trim_end_matches(['.', '!', '?']).trim_end(), 200);
    (!line.is_empty()).then(|| line.to_string())
}

/// The name of a file that an address ends in (nothing when it does not name one).
fn file_name(address: &str) -> String {
    let path = address.split(['?', '#']).next().unwrap_or_default();
    let last = path.rsplit('/').next().unwrap_or_default();
    if last.contains('.') { crate::graphemes::head(last, 80).to_string() } else { String::new() }
}

struct Tab {
    id: TabId,
    web: Retained<AnyObject>,
    wire: Retained<Wire>,
    /// The page it holds is the blank one that was loaded into it (`Page::blank`), so a change of the pane's ground loads it again in the new colour.
    blank: Cell<bool>,
}

/// The layer of the window that the pages stand in: the window's own composition, which only a build with the feature `native-browser` has (GPUI Fast: `Window::enable_window_composition`).
/// A build without it says so and the window keeps its pictures.
#[cfg(feature = "native-browser")]
pub(super) mod surface {
    use gpui_kit::{Bounds, Pixels, Window, WindowCompositionSurface};

    pub struct Surface(WindowCompositionSurface);

    impl Surface {
        /// Takes the window into composition and makes the container; the number is the container's `NSView`.
        pub fn new(window: &Window) -> Result<(Surface, usize), String> {
            let composition = window.enable_window_composition().map_err(|error| format!("the window cannot hold a native view: {error}"))?;
            let surface = composition.create_native_surface().map_err(|error| format!("the native view could not be made: {error}"))?;
            let handle = surface.platform_surface().and_then(|surface| surface.platform_handle()).map_err(|error| format!("the native view has no handle: {error}"))?;
            let pointer = *handle.downcast::<usize>().map_err(|_| "the native view is not an AppKit view".to_string())?;
            Ok((Surface(surface), pointer))
        }

        /// The container is put in `bounds` (the window's points) and shown. False when the window has no surface to put it in.
        pub fn show(&self, window: &Window, bounds: Bounds<Pixels>) -> bool {
            let Ok(surface) = self.0.platform_surface() else { return false };
            let _ = surface.set_bounds(bounds.to_device_pixels(window.scale_factor()));
            let _ = surface.set_visible(true);
            true
        }

        pub fn hide(&self) {
            if let Ok(surface) = self.0.platform_surface() {
                let _ = surface.set_visible(false);
            }
        }
    }
}

/// The same, for the build that has no layers in the window: it cannot make the container, so no native page is ever made.
#[cfg(not(feature = "native-browser"))]
pub(super) mod surface {
    use gpui_kit::{Bounds, Pixels, Window};

    pub struct Surface;

    impl Surface {
        pub fn new(_window: &Window) -> Result<(Surface, usize), String> {
            Err("this build has no layers in the window to put a native view in (the feature `native-browser`)".to_string())
        }

        pub fn show(&self, _window: &Window, _bounds: Bounds<Pixels>) -> bool {
            false
        }

        pub fn hide(&self) {}
    }
}

/// What this Mac can do for a native page.
pub fn caps() -> Caps {
    if !webkit() {
        return Caps::default();
    }
    let persistent = AnyClass::get(c"WKWebsiteDataStore").is_some_and(|store| {
        // SAFETY: `respondsToSelector:` asked of a class, which is an object.
        let yes: Bool = unsafe { msg_send![store, respondsToSelector: sel!(dataStoreForIdentifier:)] };
        yes.as_bool()
    }) && AnyClass::get(c"WKWebView").is_some();
    Caps { composition: cfg!(feature = "native-browser"), persistent_store: persistent }
}

/// The most lines that the presses outside the page may write in one run of the window. A window in good order writes one when its state changes (a press of the head that finds the same window
/// in the same state is not written again at once), so this is a bound for a window that is not in good order, and the log's own start and end lines are never pushed out by a flood of presses.
const MOST_PRESS_LINES: u32 = 400;

/// How long a press that finds the same state as the last one written waits before it is written again: a window that stays in a state that is not right then says so about every twenty
/// seconds, with the counts of what was heard.
const SAME_STATE_AGAIN: Duration = Duration::from_secs(20);

/// Which of the three buttons an `NSEventType` is about (the left, the right, and every other), and whether it is the lift of it.
fn button_of(kind: usize) -> Option<(usize, bool)> {
    match kind {
        1 => Some((0, false)),
        2 => Some((0, true)),
        3 => Some((1, false)),
        4 => Some((1, true)),
        25 => Some((2, false)),
        26 => Some((2, true)),
        _ => None,
    }
}

/// How many of the presses that the system sent the window's input has not taken, not counting the one that is being told of now (it is on its way): a window that takes what it is sent says 0,
/// and a window that takes nothing says how many it was sent, up to three.
fn lag_of(sent: u64, took: u64) -> u64 {
    sent.saturating_sub(took).saturating_sub(1).min(3)
}

/// What two presses outside the page must have in common for the second not to be written again at once: what it reaches, whether a frame was drawn since the last line, how far the window's input
/// lags, and the state.
fn signature_of(reaches: &str, moved: bool, lag: u64, state: &str) -> String {
    format!("{reaches}|{moved}|{lag}|{state}")
}

/// A place in whole points as the log says it: left, top, width and height.
fn place_words(at: [f64; 4]) -> String {
    format!("{} {} {} {}", at[0].round() as i64, at[1].round() as i64, at[2].round() as i64, at[3].round() as i64)
}

/// The class of the view that a press at `at` (the window's points from its bottom left) would reach, asked the way the window's composition asks (`hitTest:` of the window's own view, with
/// the point in its parent's terms). It runs no handler of the window: the overlay answers from the regions it was given at its last frame.
fn view_under(own: &AnyObject, at: NSPoint) -> String {
    // SAFETY: `superview`, `convertPoint:fromView:` and `hitTest:` are the views' own, asked on the main thread by the monitor, which is outside the window's updates.
    unsafe {
        let parent: Option<Retained<AnyObject>> = msg_send![own, superview];
        let Some(parent) = parent else { return "no view".to_string() };
        let point: NSPoint = msg_send![&*parent, convertPoint: at, fromView: None::<&AnyObject>];
        let hit: Option<Retained<AnyObject>> = msg_send![own, hitTest: point];
        hit.as_deref().map_or_else(|| "nothing".to_string(), class_name)
    }
}

/// What the page's watch has heard of the mouse and of the frames, kept for the lines of the window's log. A press that the page never saw, a lift that never came and a window that stopped
/// drawing show in these and in where the container stands; nothing of a page is kept here, no address, no title, no text.
#[derive(Default)]
struct Heard {
    /// The presses and the lifts heard in the window for the left, the right and the other buttons.
    downs: [Cell<u32>; 3],
    ups: [Cell<u32>; 3],
    /// The place that the pane last gave the container, in the window's points (left, top, width, height); none while the page's card is not drawn.
    slot: Cell<Option<[f64; 4]>>,
    /// What the window's own input took of the mouse, told by the window (`Host::took`): presses, lifts and moves.
    took: [Cell<u64>; 3],
    /// How many frames put the page in its place, and when the last did; and how many had by the last line of a press.
    frames: Cell<u64>,
    last_frame: Cell<Option<Instant>>,
    told_frames: Cell<u64>,
    /// What the window believed at its last frame, as it said it (`Host::believes`).
    believes: RefCell<String>,
    /// The state that the last line of a press told and when, and how many lines of presses were written.
    told: RefCell<(String, Option<Instant>)>,
    written: Cell<u32>,
}

impl Heard {
    /// Whether a press that finds `state` is written: when it is not the state that the last line told, or when that was long ago, and while the budget lasts.
    fn wants_line(&self, state: &str, now: Instant) -> bool {
        if self.written.get() >= MOST_PRESS_LINES {
            return false;
        }
        let mut told = self.told.borrow_mut();
        if told.0 == state && told.1.is_some_and(|at| now.saturating_duration_since(at) < SAME_STATE_AGAIN) {
            return false;
        }
        *told = (state.to_string(), Some(now));
        self.written.set(self.written.get() + 1);
        true
    }

    /// The window as the system says it, in plain words: whether it is the one in front, whether the app is, whether AppKit sees it, who has the keyboard, whether a sheet or a modal loop is up, how
    /// many windows hang on it, where the container stands beside the place the pane gave it, and what the window believes.
    fn state(&self, container: &AnyObject) -> String {
        let yes = |on: bool| if on { "yes" } else { "no" };
        let mut said: Vec<String> = Vec::new();
        // SAFETY: plain reads of the container, of its window and of the app on the main thread, where the monitor and the window's frame ask; nothing that is read is kept.
        unsafe {
            let window: Option<Retained<AnyObject>> = msg_send![container, window];
            let Some(window) = window else { return "the container is in no window".to_string() };
            let key: Bool = msg_send![&*window, isKeyWindow];
            said.push(format!("window in front {}", yes(key.as_bool())));
            if let Ok(app_class) = class(c"NSApplication") {
                let app: Retained<AnyObject> = msg_send![app_class, sharedApplication];
                let active: Bool = msg_send![&*app, isActive];
                said.push(format!("app in front {}", yes(active.as_bool())));
                let modal: Option<Retained<AnyObject>> = msg_send![&*app, modalWindow];
                said.push(format!("modal loop {}", yes(modal.is_some())));
                if !key.as_bool() {
                    let other: Option<Retained<AnyObject>> = msg_send![&*app, keyWindow];
                    said.push(format!("the key window is {}", other.as_deref().map_or_else(|| "none".to_string(), class_name)));
                }
            }
            let seen: usize = msg_send![&*window, occlusionState];
            said.push(format!("AppKit sees the window {}", yes(seen & 2 != 0)));
            let holder = responder_in(&window, Some(container)).holder();
            let responder: Option<Retained<AnyObject>> = msg_send![&*window, firstResponder];
            let in_what = match responder.as_deref() {
                None => "nothing".to_string(),
                Some(responder) if std::ptr::eq(responder as *const AnyObject, &*window as *const AnyObject) => "the window itself".to_string(),
                Some(responder) => class_name(responder),
            };
            let who = match holder {
                Holder::Page => "page",
                Holder::Window => "window",
                Holder::Nobody => "nobody",
            };
            said.push(format!("keyboard {who} in {in_what}"));
            let sheet: Option<Retained<AnyObject>> = msg_send![&*window, attachedSheet];
            said.push(format!("sheet {}", yes(sheet.is_some())));
            let children: Option<Retained<AnyObject>> = msg_send![&*window, childWindows];
            let count: usize = match children.as_deref() {
                Some(list) => msg_send![list, count],
                None => 0,
            };
            said.push(format!("child windows {count}"));
            // Where the container stands, from the window's top left, in points.
            let own: NSRect = msg_send![container, bounds];
            let in_window: NSRect = msg_send![container, convertRect: own, toView: None::<&AnyObject>];
            let content: Option<Retained<AnyObject>> = msg_send![&*window, contentView];
            let height = match content.as_deref() {
                Some(content) => {
                    let frame: NSRect = msg_send![content, bounds];
                    frame.size.height
                }
                None => 0.0,
            };
            let hidden: Bool = msg_send![container, isHiddenOrHasHiddenAncestor];
            let there = [in_window.origin.x, height - in_window.origin.y - in_window.size.height, in_window.size.width, in_window.size.height];
            said.push(format!("container {} {}", place_words(there), if hidden.as_bool() { "hidden" } else { "shown" }));
        }
        said.push(match self.slot.get() {
            Some(slot) => format!("the pane gave {}", place_words(slot)),
            None => "the pane gave no place".to_string(),
        });
        said.push(format!("window believes {}", self.believes.borrow()));
        said.join(", ")
    }

    /// What the pointer's way into the window looks like, in plain words: what the system says is down, whether the window takes moved events and how many tracking areas its view has, the counts of
    /// what was heard, and how long ago the page was last put in its place by a frame.
    fn pointer(&self, own: Option<&AnyObject>) -> String {
        let mut said: Vec<String> = Vec::new();
        if let Ok(nsevent) = class(c"NSEvent") {
            // SAFETY: a class method of `NSEvent` that answers a mask.
            let down: usize = unsafe { msg_send![nsevent, pressedMouseButtons] };
            said.push(format!("the system says buttons down {down}"));
        }
        if let Some(own) = own {
            // SAFETY: plain reads of the window's own view and its window on the main thread.
            unsafe {
                let areas: Option<Retained<AnyObject>> = msg_send![own, trackingAreas];
                let count: usize = match areas.as_deref() {
                    Some(list) => msg_send![list, count],
                    None => 0,
                };
                said.push(format!("tracking areas {count}"));
                let window: Option<Retained<AnyObject>> = msg_send![own, window];
                if let Some(window) = window {
                    let moved: Bool = msg_send![&*window, acceptsMouseMovedEvents];
                    said.push(format!("window takes moved events {}", if moved.as_bool() { "yes" } else { "no" }));
                }
            }
        }
        let names = ["left", "right", "other"];
        let counts: Vec<String> = names.iter().enumerate().map(|(at, name)| format!("{name} {} down {} up", self.downs[at].get(), self.ups[at].get())).collect();
        said.push(format!("the system sent {}", counts.join(", ")));
        said.push(format!("the window's input took {} presses, {} lifts and {} moves", self.took[0].get(), self.took[1].get(), self.took[2].get()));
        let last = self.last_frame.get().map_or_else(|| "never".to_string(), |at| format!("{} ms ago", Instant::now().saturating_duration_since(at).as_millis()));
        let since = self.frames.get().saturating_sub(self.told_frames.get());
        said.push(format!("frames that put the page in its place {}, {since} of them since the last line of a press, the last {last}", self.frames.get()));
        said.join(", ")
    }

    /// A press outside the page while the page is in front: two lines of the window's log, when `wants_line` says so.
    fn press_outside(&self, container: &AnyObject, own: Option<&AnyObject>, at: NSPoint, button: usize) {
        let reaches = own.map_or_else(|| "nothing known".to_string(), |own| view_under(own, at));
        let state = self.state(container);
        let moved = self.frames.get() > self.told_frames.get();
        let sent: u64 = self.downs.iter().map(|count| u64::from(count.get())).sum();
        let lag = lag_of(sent, self.took[0].get());
        if !self.wants_line(&signature_of(&reaches, moved, lag, &state), Instant::now()) {
            return;
        }
        let name = ["left", "right", "other"][button.min(2)];
        crate::window_log::note(&format!("press outside the page, {name} button, the press reaches {reaches}, {state}"));
        crate::window_log::note(&format!("after that press: {}", self.pointer(own)));
        self.told_frames.set(self.frames.get());
    }
}

/// The pages of a window on a Mac: the container that the composition gives, a web view in it for each tab, and the store that they keep their logins in.
pub struct Page {
    freezing: RefCell<std::rc::Weak<()>>,
    surface: surface::Surface,
    container: Retained<AnyObject>,
    /// The window's own view, which the keyboard is given back to when a page that has it is hidden or taken out. Nothing when the window's handle did not give it; the container's
    /// parent is it in a build that has layers in the window, and `give_back` falls back to that.
    own_view: Option<Retained<AnyObject>>,
    events: Arc<Events>,
    store: Retained<AnyObject>,
    world: Retained<AnyObject>,
    tabs: RefCell<Vec<Tab>>,
    shown: Cell<Option<TabId>>,
    /// The tab and size that the web view was last fitted to the container for.
    fitted: Cell<(Option<TabId>, f64, f64)>,
    monitor: RefCell<Option<Retained<AnyObject>>>,
    /// The colour of the pane's ground that the views were last given as the colour under their pages (`Host::ground`); a view made later is given it too.
    ground: Cell<Option<[u8; 4]>>,
    /// What the watch of presses heard and what the window believed, for the lines of the window's log.
    heard: Rc<Heard>,
}

impl Page {
    /// A host in `window`, with the person's store named by `root`. Finds WebKit, takes the window into composition and makes the container; any of them can fail, and the window then
    /// keeps its pictures.
    pub fn new(window: &Window, events: Arc<Events>, root: &Path) -> Result<Page, String> {
        if !webkit() {
            return Err("this build has no WebKit to show pages with".to_string());
        }
        if !caps().persistent_store {
            return Err("this Mac's WebKit cannot keep logins between runs".to_string());
        }
        // The layer comes first: a window that cannot make one (a test, a build with no layers) leaves no store of the person's behind.
        let (surface, pointer) = surface::Surface::new(window)?;
        let identifier = model::uuid_text(model::store_identifier(root));
        // SAFETY: plain messages to Foundation and WebKit classes that were found above; each answer is checked.
        let (store, world) = unsafe {
            let alloc: Allocated<AnyObject> = msg_send![class(c"NSUUID")?, alloc];
            let uuid: Option<Retained<AnyObject>> = msg_send![alloc, initWithUUIDString: &*ns(&identifier)];
            let uuid = uuid.ok_or_else(|| "the store's name is not an identifier".to_string())?;
            let store: Option<Retained<AnyObject>> = msg_send![class(c"WKWebsiteDataStore")?, dataStoreForIdentifier: &*uuid];
            let world: Option<Retained<AnyObject>> = msg_send![class(c"WKContentWorld")?, worldWithName: &*ns(WORLD)];
            (store.ok_or_else(|| "the store could not be opened".to_string())?, world.ok_or_else(|| "the world of the pick could not be made".to_string())?)
        };
        // SAFETY: the pointer is the container's `NSView`, which `surface` keeps alive; it is retained once more so that it outlives any order of drops.
        let container = unsafe { Retained::retain(pointer as *mut AnyObject) }.ok_or_else(|| "the native view is empty".to_string())?;
        let page = Page {
            surface,
            container,
            own_view: view_of(window),
            events,
            store,
            world,
            freezing: RefCell::default(),
            tabs: RefCell::new(Vec::new()),
            shown: Cell::new(None),
            fitted: Cell::new((None, 0.0, 0.0)),
            monitor: RefCell::new(None),
            ground: Cell::new(None),
            heard: Rc::new(Heard::default()),
        };
        page.watch_presses();
        Ok(page)
    }

    /// A mouse press on the page is told to the window, which then gives the page its focus (the system gives the web view the keyboard, and the window's own focus is told). Every press and every lift in the
    /// window is counted, and a press that lands outside the page while the page is in front is written in the window's log (`Heard::press_outside`): what it would reach, who has the keyboard, where the
    /// container stands. A press that the window never took, or a window that is not the one in front, is told there and nowhere else.
    fn watch_presses(&self) {
        let container = &*self.container as *const AnyObject as usize;
        let events = self.events.clone();
        let heard = self.heard.clone();
        let own = self.own_view.clone();
        let handler = RcBlock::new(move |event: NonNull<AnyObject>| -> *mut AnyObject {
            let container = container as *const AnyObject;
            // SAFETY: the monitor is removed before the container goes (`Drop`), and the event is the system's own `NSEvent`.
            unsafe {
                let event_ref = event.as_ref();
                let same: Option<Retained<AnyObject>> = msg_send![event_ref, window];
                let mine: Option<Retained<AnyObject>> = msg_send![&*container, window];
                if let (Some(same), Some(mine)) = (same, mine)
                    && Retained::as_ptr(&same) == Retained::as_ptr(&mine)
                {
                    let kind: usize = msg_send![event_ref, type];
                    let Some((button, lift)) = button_of(kind) else { return event.as_ptr() };
                    let counter = if lift { &heard.ups[button] } else { &heard.downs[button] };
                    counter.set(counter.get().saturating_add(1));
                    if !lift {
                        let at: NSPoint = msg_send![event_ref, locationInWindow];
                        let local: NSPoint = msg_send![&*container, convertPoint: at, fromView: None::<&AnyObject>];
                        let hidden: Bool = msg_send![&*container, isHidden];
                        let bounds: NSRect = msg_send![&*container, bounds];
                        let inside = local.x >= 0.0 && local.y >= 0.0 && local.x < bounds.size.width && local.y < bounds.size.height;
                        if inside && !hidden.as_bool() {
                            events.push(Event::Pressed);
                        } else if !hidden.as_bool() {
                            heard.press_outside(&*container, own.as_deref(), at, button);
                        }
                    }
                }
            }
            event.as_ptr()
        });
        // The mask is the three buttons going down: left (1), right (3) and the others (25), and their lifts (2, 4 and 26), which are only counted.
        let mask: u64 = (1 << 1) | (1 << 2) | (1 << 3) | (1 << 4) | (1 << 25) | (1 << 26);
        let Ok(nsevent) = class(c"NSEvent") else { return };
        // SAFETY: `addLocalMonitorForEventsMatchingMask:handler:` copies the block and answers the token that removes it.
        let token: Option<Retained<AnyObject>> = unsafe { msg_send![nsevent, addLocalMonitorForEventsMatchingMask: mask, handler: &*handler] };
        *self.monitor.borrow_mut() = token;
    }

    /// Makes a tab's web view, with its wire, and puts it in the container (hidden).
    fn make(&self, id: TabId) -> Result<Tab, String> {
        let wire = Wire::new(self.events.clone(), id);
        // SAFETY: plain messages to WebKit classes that exist (`webkit()` found them) with the arguments their headers say.
        let web = unsafe {
            let configuration: Retained<AnyObject> = msg_send![class(c"WKWebViewConfiguration")?, new];
            let _: () = msg_send![&*configuration, setWebsiteDataStore: &*self.store];
            let _: () = msg_send![&*configuration, setApplicationNameForUserAgent: &*ns(&application_name(env!("CARGO_PKG_VERSION")))];
            let controller: Option<Retained<AnyObject>> = msg_send![&*configuration, userContentController];
            if let Some(controller) = controller {
                let _: () = msg_send![&*controller, addScriptMessageHandler: &*wire, contentWorld: &*self.world, name: &*ns(super::pick::HANDLER)];
            }
            let preferences: Option<Retained<AnyObject>> = msg_send![&*configuration, preferences];
            if let Some(preferences) = preferences {
                // A script that opens a window with no press of the person behind it (an advertisement as a page loads) is given none, as the PC's browser gives none (`windows/nav.rs`): a tab
                // that comes in front of the page they are on takes the keyboard from the address that they are typing. A window that a press asks for is made as it was (`new_window`).
                if responds(&preferences, sel!(setJavaScriptCanOpenWindowsAutomatically:)) {
                    let _: () = msg_send![&*preferences, setJavaScriptCanOpenWindowsAutomatically: Bool::NO];
                }
                if responds(&preferences, sel!(_setDeveloperExtrasEnabled:)) {
                    let _: () = msg_send![&*preferences, _setDeveloperExtrasEnabled: Bool::YES];
                }
            }
            let allocated: Allocated<AnyObject> = msg_send![class(c"WKWebView")?, alloc];
            let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
            let web: Retained<AnyObject> = msg_send![allocated, initWithFrame: frame, configuration: &*configuration];
            let _: () = msg_send![&*web, setNavigationDelegate: &*wire];
            let _: () = msg_send![&*web, setUIDelegate: &*wire];
            let _: () = msg_send![&*web, setAllowsBackForwardNavigationGestures: Bool::YES];
            if responds(&web, sel!(setInspectable:)) {
                let _: () = msg_send![&*web, setInspectable: Bool::YES];
            }
            // Width and height follow the container between the window's own asks (`NSViewWidthSizable | NSViewHeightSizable`).
            let _: () = msg_send![&*web, setAutoresizingMask: 18usize];
            let _: () = msg_send![&*web, setHidden: Bool::YES];
            for key in WATCHED {
                let _: () = msg_send![&*web, addObserver: &*wire, forKeyPath: &*ns(key), options: 0usize, context: null_mut::<c_void>()];
            }
            let _: () = msg_send![&*self.container, addSubview: &*web];
            web
        };
        if let Some(rgba) = self.ground.get() {
            under_page(&web, rgba);
        }
        Ok(Tab { id, web, wire, blank: Cell::new(false) })
    }

    /// Whether the tab holds the blank page that it was given (`Tab::blank`).
    fn set_blank(&self, tab: TabId, blank: bool) {
        if let Some(held) = self.tabs.borrow().iter().find(|held| held.id == tab) {
            held.blank.set(blank);
        }
    }

    /// The view that the keyboard is given back to: the window's own, or, where the handle did not give it, the one that the container stands in.
    fn own_view(&self) -> Option<Retained<AnyObject>> {
        // SAFETY: `superview` is the view's own.
        self.own_view.clone().or_else(|| unsafe { msg_send![&*self.container, superview] })
    }

    /// Who has the keyboard now.
    fn holder_now(&self) -> Holder {
        window_of(&self.container).map_or(Holder::Window, |window| responder_in(&window, Some(&*self.container)).holder())
    }

    /// The keyboard goes to the window's own view, unless that view (or a view that is not a page's) has it already. A system view that has the keyboard and is hidden, or taken out
    /// of the window, leaves it with the window itself, where a letter reaches nothing; so this is done BEFORE a page is hidden, and again for the keyboard that is found lost.
    fn give_back(&self) {
        let (Some(window), Some(own)) = (window_of(&self.container), self.own_view()) else { return };
        if responder_in(&window, Some(&*self.container)).holder() != Holder::Window {
            make_first(&window, &own);
        }
    }

    /// The same, for the keyboard that is in `view` or under it: it goes to the window's own view before that view is hidden or taken out.
    fn give_back_from(&self, view: &AnyObject) {
        let (Some(window), Some(own)) = (window_of(&self.container), self.own_view()) else { return };
        if keyboard_is_in(&window, view) {
            make_first(&window, &own);
        }
    }

    /// Lets go of a tab's web view in the order that the system wants: the watching ends before the object does.
    fn release(&self, tab: &Tab) {
        // A page that waits for a dialog or a file is answered before its view goes: a page that is never answered stays stopped, and the web view complains of it.
        tab.wire.end_sheets();
        // The keyboard may be in the page that is taken out: it is given back first, or the window itself would have it.
        self.give_back_from(&tab.web);
        // SAFETY: undoing what `make` did, on the same objects.
        unsafe {
            for key in WATCHED {
                let _: () = msg_send![&*tab.web, removeObserver: &*tab.wire, forKeyPath: &*ns(key)];
            }
            let _: () = msg_send![&*tab.web, setNavigationDelegate: None::<&AnyObject>];
            let _: () = msg_send![&*tab.web, setUIDelegate: None::<&AnyObject>];
            let _: () = msg_send![&*tab.web, stopLoading];
            let configuration: Option<Retained<AnyObject>> = msg_send![&*tab.web, configuration];
            let controller: Option<Retained<AnyObject>> = configuration.as_deref().and_then(|configuration| msg_send![configuration, userContentController]);
            if let Some(controller) = controller {
                let _: () = msg_send![&*controller, removeScriptMessageHandlerForName: &*ns(super::pick::HANDLER), contentWorld: &*self.world];
                // The record's handler stands in the page's own world and holds the wire as the pick's does: it goes with the view where a record was armed (a handler that was never added is no error).
                if let Some(page_world) = page_world() {
                    let _: () = msg_send![&*controller, removeScriptMessageHandlerForName: &*ns(capture::HANDLER), contentWorld: &*page_world];
                }
            }
            let _: () = msg_send![&*tab.web, removeFromSuperview];
        }
    }

    fn web_of(&self, tab: TabId) -> Option<Retained<AnyObject>> {
        self.tabs.borrow().iter().find(|held| held.id == tab).map(|held| held.web.clone())
    }

    /// The shown tab's web view is as big as the container. Asked after the container moves and after another tab is shown.
    fn fit(&self) {
        // SAFETY: `bounds` and `setFrame:` are the view's own.
        unsafe {
            let bounds: NSRect = msg_send![&*self.container, bounds];
            let now = (self.shown.get(), bounds.size.width, bounds.size.height);
            if self.fitted.get() == now {
                return;
            }
            self.fitted.set(now);
            if let Some(web) = self.shown.get().and_then(|tab| self.web_of(tab)) {
                let _: () = msg_send![&*web, setFrame: NSRect::new(NSPoint::new(0.0, 0.0), bounds.size)];
            }
        }
    }

    /// Loads a page that has no address (a blank tab), in the colour of the pane's ground where it is known.
    fn blank(&self, web: &AnyObject) {
        let page = blank_page(self.ground.get());
        // SAFETY: `loadHTMLString:baseURL:` with a string and no base.
        let _: Option<Retained<AnyObject>> = unsafe { msg_send![web, loadHTMLString: &*ns(&page), baseURL: None::<&AnyObject>] };
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        if let (Some(monitor), Ok(nsevent)) = (self.monitor.borrow_mut().take(), class(c"NSEvent")) {
            // SAFETY: the token is what `addLocalMonitorForEventsMatchingMask:handler:` answered.
            let _: () = unsafe { msg_send![nsevent, removeMonitor: &*monitor] };
        }
        // The pages go out of the window with this: the keyboard must not be left in them, or with the window itself.
        self.give_back();
        let tabs: Vec<Tab> = self.tabs.borrow_mut().drain(..).collect();
        for tab in &tabs {
            self.release(tab);
        }
        let _ = &self.surface;
    }
}

impl Host for Page {
    fn place(&self, window: &mut Window, bounds: Option<Bounds<Pixels>>) {
        let bounds = bounds.filter(|bounds| bounds.size.width > px(2.0) && bounds.size.height > px(2.0));
        // What the pane gave is kept for the lines of the log, which put it beside where the container stands.
        self.heard.slot.set(bounds.map(|bounds| [bounds.origin.x, bounds.origin.y, bounds.size.width, bounds.size.height].map(|at| f64::from(f32::from(at)))));
        match bounds {
            Some(bounds) => {
                self.heard.frames.set(self.heard.frames.get().saturating_add(1));
                self.heard.last_frame.set(Some(Instant::now()));
                if self.surface.show(window, bounds) {
                    self.fit();
                }
            }
            None => {
                // The container is about to be hidden. A view that has the keyboard and is hidden leaves it with the window itself: it goes back to the window's own view first.
                self.give_back();
                self.surface.hide();
            }
        }
    }

    fn facts(&self) -> Vec<String> {
        vec![self.heard.state(&self.container), self.heard.pointer(self.own_view.as_deref())]
    }

    fn believes(&self, words: &str) {
        let mut held = self.heard.believes.borrow_mut();
        if *held != words {
            *held = words.to_string();
        }
    }

    fn took(&self, what: Took) {
        let count = &self.heard.took[match what {
            Took::Press => 0,
            Took::Lift => 1,
            Took::Move => 2,
        }];
        count.set(count.get().saturating_add(1));
    }

    fn ground(&self, rgba: [u8; 4]) {
        if self.ground.replace(Some(rgba)) == Some(rgba) {
            return;
        }
        for held in self.tabs.borrow().iter() {
            under_page(&held.web, rgba);
            // A tab that still holds its blank page is given it again in the new colour: the page that a web view keeps until the next one paints is what a navigation from it shows first.
            if held.blank.get() {
                self.blank(&held.web);
            }
        }
    }

    fn sees(&self) -> capture::Sees {
        // The script is put into the page itself (`record`): a system that has no page world or no user scripts of a world cannot, and says nothing is seen.
        if page_world().is_some() && class(c"WKUserScript").is_ok() { capture::Sees::Scripts } else { capture::Sees::Nothing }
    }

    fn record(&self, tab: TabId, script: Option<&str>) -> bool {
        let Some(web) = self.web_of(tab) else { return false };
        let wire = self.tabs.borrow().iter().find(|held| held.id == tab).map(|held| held.wire.clone());
        wire.is_some_and(|wire| put_record(&web, &wire, script))
    }

    fn open(&self, tab: TabId, url: &str) -> Result<(), String> {
        let made = self.make(tab)?;
        let web = made.web.clone();
        made.blank.set(url.is_empty());
        self.tabs.borrow_mut().push(made);
        if url.is_empty() {
            self.blank(&web);
        } else {
            self.go(tab, Go::Url(url.to_string()));
        }
        Ok(())
    }

    fn select(&self, tab: TabId) {
        for held in self.tabs.borrow().iter() {
            let hide = held.id != tab;
            if hide {
                // The page put away may have the keyboard: it goes back to the window's own view before that page is hidden (the window then gives it to the page in front).
                self.give_back_from(&held.web);
            }
            // SAFETY: `setHidden:` is the view's own.
            let _: () = unsafe { msg_send![&*held.web, setHidden: Bool::new(hide)] };
        }
        self.shown.set(Some(tab));
        self.fit();
    }

    fn close(&self, tab: TabId) {
        let removed = {
            let mut tabs = self.tabs.borrow_mut();
            tabs.iter().position(|held| held.id == tab).map(|at| tabs.remove(at))
        };
        if let Some(removed) = removed {
            self.release(&removed);
            if self.shown.get() == Some(tab) {
                self.shown.set(None);
            }
        }
    }

    fn go(&self, tab: TabId, to: Go) {
        let Some(web) = self.web_of(tab) else { return };
        // SAFETY: the navigation messages of a `WKWebView`; the navigation each answers is not needed.
        unsafe {
            match to {
                Go::Url(address) => {
                    if !model::allowed_page(&address) {
                        return;
                    }
                    if let Some(request) = request_of(address.trim()) {
                        // An address takes the tab away from the blank page it was given.
                        self.set_blank(tab, false);
                        let _: Option<Retained<AnyObject>> = msg_send![&*web, loadRequest: &*request];
                    }
                }
                Go::Back => {
                    self.set_blank(tab, false);
                    let _: Option<Retained<AnyObject>> = msg_send![&*web, goBack];
                }
                Go::Forward => {
                    self.set_blank(tab, false);
                    let _: Option<Retained<AnyObject>> = msg_send![&*web, goForward];
                }
                Go::Reload => {
                    let _: Option<Retained<AnyObject>> = msg_send![&*web, reload];
                }
                Go::HardReload => {
                    let _: Option<Retained<AnyObject>> = msg_send![&*web, reloadFromOrigin];
                }
                Go::Stop => {
                    let _: () = msg_send![&*web, stopLoading];
                }
            }
        }
    }

    fn zoom(&self, tab: TabId, zoom: f64) {
        if let Some(web) = self.web_of(tab) {
            // SAFETY: `setPageZoom:` takes a number.
            let _: () = unsafe { msg_send![&*web, setPageZoom: zoom.clamp(0.25, 5.0)] };
        }
    }

    fn find(&self, tab: TabId, text: &str, backwards: bool) {
        let Some(web) = self.web_of(tab) else { return };
        let Ok(find_class) = class(c"WKFindConfiguration") else { return };
        let events = self.events.clone();
        let done = RcBlock::new(move |result: NonNull<AnyObject>| {
            // SAFETY: the result is a `WKFindResult`.
            let found: Bool = unsafe { msg_send![result.as_ref(), matchFound] };
            events.push(Event::Found { tab, found: found.as_bool() });
        });
        // SAFETY: `findString:withConfiguration:completionHandler:` is given a string, a configuration and a block, which it copies.
        unsafe {
            let configuration: Retained<AnyObject> = msg_send![find_class, new];
            let _: () = msg_send![&*configuration, setBackwards: Bool::new(backwards)];
            let _: () = msg_send![&*configuration, setCaseSensitive: Bool::NO];
            let _: () = msg_send![&*configuration, setWraps: Bool::YES];
            let _: () = msg_send![&*web, findString: &*ns(text), withConfiguration: &*configuration, completionHandler: &*done];
        }
    }

    fn script(&self, tab: TabId, source: &str) {
        let Some(web) = self.web_of(tab) else { return };
        // SAFETY: `evaluateJavaScript:inFrame:inContentWorld:completionHandler:` with no frame (the page's main one) and no handler.
        let _: () = unsafe {
            msg_send![&*web, evaluateJavaScript: &*ns(source), inFrame: None::<&AnyObject>, inContentWorld: &*self.world, completionHandler: None::<&DynBlock<dyn Fn(*mut AnyObject, *mut AnyObject)>>]
        };
    }

    fn freeze(&self, tab: TabId) -> Option<futures::channel::oneshot::Receiver<(Vec<u8>, (u32, u32))>> {
        let web = self.web_of(tab)?;
        let world = self.world.clone();
        let (tx, rx) = futures::channel::oneshot::channel();
        let sender = Rc::new(RefCell::new(Some(tx)));
        // A second snapshot must not restore the page while the first one is still masked.
        if self.freezing.borrow().upgrade().is_some() { return None }
        let guard = Rc::new(());
        self.freezing.replace(Rc::downgrade(&guard));
        let held = web.clone();
        let source = format!("{}\nwindow.__cursioShotMask?.ok ? JSON.stringify([innerWidth, innerHeight]) : ''", super::pick::SHOT_MASK);
        // Both WebKit callbacks run on the main thread. The verdict is a string from our isolated world.
        let ready = RcBlock::new(move |value: *mut AnyObject, error: *mut AnyObject| {
            let web = held.clone();
            let layer = world.clone();
            let guard = guard.clone();
            let restore = move || unsafe {
                let _hold = &guard;
                let _: () = msg_send![&*web, evaluateJavaScript: &*ns(super::pick::SHOT_UNMASK), inFrame: None::<&AnyObject>, inContentWorld: &*layer,
                    completionHandler: None::<&DynBlock<dyn Fn(*mut AnyObject, *mut AnyObject)>>];
            };
            let size = unsafe { value.as_ref() }.filter(|_| error.is_null())
                .and_then(|value| serde_json::from_str::<(u32, u32)>(&text_of(value)).ok());
            let Some(size) = size.filter(|&(w, h)| w > 0 && h > 0 && w <= 16384 && h <= 16384) else {
                restore();
                return;
            };
            let sender = sender.clone();
            let done = RcBlock::new(move |image: *mut AnyObject, error: *mut AnyObject| {
                restore();
                if error.is_null() && let Some(tx) = sender.borrow_mut().take()
                    && !tx.is_canceled() && let Some(bytes) = unsafe { image.as_ref() }.and_then(png_of) {
                    let _ = tx.send((bytes, size));
                }
            });
            // WebKit copies the block. A nil configuration captures only this view's visible bounds.
            unsafe {
                let _: () = msg_send![&*held, takeSnapshotWithConfiguration: None::<&AnyObject>, completionHandler: &*done];
            }
        });
        unsafe {
            let _: () = msg_send![&*web, evaluateJavaScript: &*ns(&source), inFrame: None::<&AnyObject>, inContentWorld: &*self.world, completionHandler: &*ready];
        }
        Some(rx)
    }

    fn inspect(&self, tab: TabId) -> bool {
        let Some(web) = self.web_of(tab) else { return false };
        if !responds(&web, sel!(_inspector)) {
            return false;
        }
        // SAFETY: the inspector object is the web view's own; `show` is asked only where it answers.
        unsafe {
            let inspector: Option<Retained<AnyObject>> = msg_send![&*web, _inspector];
            match inspector {
                Some(inspector) if responds(&inspector, sel!(show)) => {
                    let _: () = msg_send![&*inspector, show];
                    true
                }
                _ => false,
            }
        }
    }

    fn focus(&self, on: bool) {
        if !on {
            self.give_back();
            return;
        }
        let Some(window) = window_of(&self.container) else { return };
        match self.shown.get().and_then(|tab| self.web_of(tab)) {
            Some(web) => make_first(&window, &web),
            // No page is shown, so there is nothing to give the keyboard to; the window's own view is better off than nobody.
            None => self.give_back(),
        }
    }

    fn holder(&self) -> Holder {
        self.holder_now()
    }

    fn has_focus(&self) -> bool {
        // SAFETY: the window's first responder is asked; it is a view when it is inside the container.
        unsafe {
            let window: Option<Retained<AnyObject>> = msg_send![&*self.container, window];
            let Some(window) = window else { return false };
            let responder: Option<Retained<AnyObject>> = msg_send![&*window, firstResponder];
            let Some(responder) = responder else { return false };
            let Ok(view_class) = class(c"NSView") else { return false };
            let is_view: Bool = msg_send![&*responder, isKindOfClass: view_class];
            if !is_view.as_bool() {
                return false;
            }
            let inside: Bool = msg_send![&*responder, isDescendantOf: &*self.container];
            inside.as_bool()
        }
    }

    fn clear_data(&self) {
        let (Ok(store_class), Ok(date_class)) = (class(c"WKWebsiteDataStore"), class(c"NSDate")) else { return };
        let events = self.events.clone();
        let done = RcBlock::new(move || events.push(Event::Cleared));
        // SAFETY: `removeDataOfTypes:modifiedSince:completionHandler:` is given the set of every kind of data, the beginning of time and a block, which it copies.
        unsafe {
            let types: Retained<AnyObject> = msg_send![store_class, allWebsiteDataTypes];
            let since: Retained<AnyObject> = msg_send![date_class, distantPast];
            let _: () = msg_send![&*self.store, removeDataOfTypes: &*types, modifiedSince: &*since, completionHandler: &*done];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page is told who asks as well as what it draws like (b4418): Safari's word first, so that a site that tells browsers by it draws the page as it does for Safari, and `Cursio/` with
    /// the version after it, which is how Cursio names itself in every user agent. Logic only: the string that is handed to WebKit.
    #[test]
    fn the_application_name_of_a_web_view_says_safari_first_and_cursio_with_its_version_last() {
        let name = application_name("1.2.3-alpha.4");
        assert!(name.starts_with(SAFARI), "{name}");
        assert!(name.ends_with(" Cursio/1.2.3-alpha.4"), "{name}");
        assert_eq!(name, format!("{SAFARI} Cursio/1.2.3-alpha.4"), "nothing else is in it");
        let now = application_name(env!("CARGO_PKG_VERSION"));
        assert!(now.ends_with(&format!(" Cursio/{}", env!("CARGO_PKG_VERSION"))), "the version of this build is what a page is told: {now}");
        assert_eq!(now.split(' ').count(), 3, "three tokens, one for Safari's version, one for Safari and one for Cursio, as a user agent is read: {now}");
    }

    #[test]
    fn nobody_has_the_keyboard_when_the_window_itself_has_it_or_the_page_that_has_it_is_hidden() {
        assert_eq!(Responder::Nobody.holder(), Holder::Nobody);
        assert_eq!(Responder::InPages { hidden: true }.holder(), Holder::Nobody);
        assert_eq!(Responder::InPages { hidden: false }.holder(), Holder::Page);
        assert_eq!(Responder::Elsewhere.holder(), Holder::Window);
    }

    /// A page that could not be reached says why in the words of `io_words` (his A1039d): the numbers are the system's network failures, which `NSURLErrorDomain` gives one each.
    #[test]
    fn a_load_that_failed_says_why_in_the_words_of_the_systems_failures() {
        let said = "Could not connect to the server.";
        assert_eq!(failure_words("NSURLErrorDomain", -1004, said), "the connection was refused");
        assert_eq!(failure_words("NSURLErrorDomain", -1001, said), "it took too long");
        // Mended to the new fact (a failed page says one plain sentence in the window's language): a name that no server answers for was said `no such host`, a text that no table of the window
        // translates; it says what the PC's browser says for it.
        assert_eq!(failure_words("NSURLErrorDomain", -1003, said), "The server's name could not be found");
        assert_eq!(failure_words("NSURLErrorDomain", -1006, said), "The server's name could not be found");
        assert_eq!(failure_words("NSURLErrorDomain", -1005, said), "the connection was lost");
        assert_eq!(failure_words("NSURLErrorDomain", -1009, said), "the network cannot be reached");
    }

    /// What has no words of its own is the first sentence of what the system said, cut to a line, and a number of another domain is not a network failure.
    #[test]
    fn a_load_that_has_no_words_of_its_own_is_told_as_the_system_told_it() {
        // Mended to the new fact (a failed page says one plain sentence in the window's language): -1200, the secure connection, was told as the system told it and has words of its own now, so the
        // failure that has none here is a rare one (`NSURLErrorCannotLoadFromNetwork`), and the text that the system adds after its first sentence is not said.
        let said = "It was not possible to load the page from the network. Try again later.";
        assert_eq!(failure_words("NSURLErrorDomain", -2000, said), "It was not possible to load the page from the network", "a failure that has no word here");
        assert_eq!(failure_words("WebKitErrorDomain", -1004, "Cannot show URL"), "Cannot show URL", "-1004 of another domain is not a refused connection");
        assert_eq!(failure_words("NSURLErrorDomain", -1004, ""), "the connection was refused", "the system's own words are not needed where we have ours");
        assert!(failure_words("NSURLErrorDomain", -2000, &"x".repeat(900)).chars().count() <= 200, "and a long text is cut");
    }

    /// A failed page is never left with no words, whatever the number and whatever the system said: one sentence, no number in it, no full stop at its end, and it is the first of the system's.
    #[test]
    fn a_failed_page_always_says_one_plain_sentence() {
        let long = "x".repeat(900);
        for code in (-3100..=-990).chain([0, 1, 100, 102, 204, 500]) {
            for domain in ["NSURLErrorDomain", "WebKitErrorDomain", "kCFErrorDomainCFNetwork", ""] {
                for said in ["", "  ", "The certificate for this server is invalid. You might be connecting to a server that is pretending to be an other one.", "Something failed!  Then it failed again?", long.as_str()] {
                    let words = failure_words(domain, code, said);
                    let first = words.chars().next().expect("a failed page says something");
                    assert!(!words.ends_with('.') && words.chars().count() <= 200, "{domain} {code} {said:?}: {words:?}");
                    assert!(!words.contains(". ") && !words.contains("! ") && !words.contains("? "), "one sentence: {domain} {code} {said:?}: {words:?}");
                    if said.trim().is_empty() {
                        assert!(first.is_alphabetic() && !words.contains(|mark: char| mark.is_ascii_digit()), "no number stands for the words: {domain} {code}: {words:?}");
                    }
                }
            }
        }
        assert_eq!(failure_words("NSURLErrorDomain", 0, ""), "The page could not be loaded", "the system said nothing and has no number for it");
    }

    /// The failures of the secure connection and the site's certificate, the server's answer and a sign-in say what the PC's browser says for them, and the name that nobody answers for too.
    #[test]
    fn the_failures_that_both_hosts_know_are_said_in_the_same_words() {
        let said = "Anything the system said.";
        for (code, words) in [
            (-1007, "The page sent the browser to an address that could not be followed"),
            (-1011, "The server's answer could not be understood"),
            (-1012, "The server asks for a sign-in that was not given"),
            (-1013, "The server asks for a sign-in that was not given"),
            (-1022, "The page is not on a secure connection"),
            (-1200, "The secure connection could not be made"),
            (-1201, "The site's certificate has expired"),
            (-1202, "The site's certificate is not valid"),
            (-1203, "The site's certificate is not valid"),
            (-1205, "The certificate that was sent to the site has errors"),
        ] {
            assert_eq!(failure_words("NSURLErrorDomain", code, said), words, "{code}");
        }
    }

    /// The watch of the mouse counts the three buttons apart, and a lift apart from a press; a move and the wheel are no button.
    #[test]
    fn the_events_of_the_three_buttons_are_told_apart_and_a_lift_from_a_press() {
        assert_eq!(button_of(1), Some((0, false)));
        assert_eq!(button_of(2), Some((0, true)));
        assert_eq!(button_of(3), Some((1, false)));
        assert_eq!(button_of(4), Some((1, true)));
        assert_eq!(button_of(25), Some((2, false)));
        assert_eq!(button_of(26), Some((2, true)));
        assert_eq!(button_of(5), None, "a move of the mouse is no button");
        assert_eq!(button_of(22), None, "and neither is the wheel");
    }

    /// A press outside the page that finds the window in the state that the last line told is written again only after a while, a press that finds another state is written at once, and the lines of
    /// a run have a bound, so that a window in good order leaves the log's own lines where they are.
    #[test]
    fn a_press_outside_the_page_is_written_when_the_state_changes_or_after_a_while_and_within_a_budget() {
        let heard = Heard::default();
        let start = Instant::now();
        assert!(heard.wants_line("a", start), "the first press is written");
        assert!(!heard.wants_line("a", start + Duration::from_secs(1)), "the same state a second later is not");
        assert!(heard.wants_line("b", start + Duration::from_secs(2)), "another state is written at once");
        assert!(!heard.wants_line("b", start + Duration::from_secs(21)), "nineteen seconds after the line of that state it is not written again");
        assert!(heard.wants_line("b", start + Duration::from_secs(23)), "twenty-one seconds after it is");
        let busy = Heard::default();
        let told = (0..MOST_PRESS_LINES + 50).filter(|at| busy.wants_line(&format!("state {at}"), start)).count();
        assert_eq!(told, MOST_PRESS_LINES as usize, "a window that is never in the same state writes no more lines than the budget");
    }

    /// How far the window's input lags behind what the system sent is counted without the press that is on its way, and stops at three; the signature of a press changes with it, with a frame drawn
    /// or not since the last line, and with what the press reaches.
    #[test]
    fn the_lag_of_the_windows_input_is_counted_without_the_press_on_its_way_and_stops_at_three() {
        assert_eq!(lag_of(1, 0), 0, "the first press is the one on its way");
        assert_eq!(lag_of(5, 4), 0, "four taken and the fifth on its way");
        assert_eq!(lag_of(5, 2), 2, "two never taken");
        assert_eq!(lag_of(9, 0), 3, "it stops at three");
        assert_eq!(lag_of(0, 3), 0, "and is never below nothing");
        let same = signature_of("GPUIOverlayView", true, 0, "state");
        assert_ne!(same, signature_of("WKWebView", true, 0, "state"), "a press that reaches the page is not a press that reaches the chrome");
        assert_ne!(same, signature_of("GPUIOverlayView", false, 0, "state"), "nor is one after which no frame was drawn");
        assert_ne!(same, signature_of("GPUIOverlayView", true, 1, "state"), "nor one that finds the window's input behind");
    }

    /// A place is told in whole points, and a hair under zero is no minus.
    #[test]
    fn a_place_is_told_in_whole_points() {
        assert_eq!(place_words([0.4, 39.6, 1200.0, 659.5]), "0 40 1200 660");
        assert_eq!(place_words([-0.2, 0.0, 10.0, 10.0]), "0 0 10 10");
    }
}

#[cfg(test)]
mod dialog_tests;
#[cfg(test)]
mod blank_tests;
#[cfg(test)]
mod challenge_real_tests;
#[cfg(test)]
mod record_real_tests;

/// The PNG of what a snapshot gave (an `NSImage`), or nothing for no image or one that cannot be made into one.
pub(crate) fn png_of(image: &AnyObject) -> Option<Vec<u8>> {
    // SAFETY: the image is an `NSImage`; `TIFFRepresentation`, `imageRepWithData:`, `representationUsingType:properties:` (4 is `NSBitmapImageFileTypePNG`)
    // and `length` and `bytes` of the `NSData` are each the class's own, and each answer is checked before it is used; the bytes are copied before the data is let go of.
    unsafe {
        let tiff: Option<Retained<AnyObject>> = msg_send![image, TIFFRepresentation];
        let reps = class(c"NSBitmapImageRep").ok()?;
        let rep: Option<Retained<AnyObject>> = msg_send![reps, imageRepWithData: &*tiff?];
        let none: Retained<AnyObject> = msg_send![class(c"NSDictionary").ok()?, new];
        let data: Option<Retained<AnyObject>> = msg_send![&*rep?, representationUsingType: 4usize, properties: &*none];
        let data = data?;
        let length: usize = msg_send![&*data, length];
        let bytes: *const c_void = msg_send![&*data, bytes];
        if bytes.is_null() || length == 0 {
            return None;
        }
        Some(std::slice::from_raw_parts(bytes.cast::<u8>(), length).to_vec())
    }
}
