//! The system's web view for the HTML visuals, on the Mac: one `WKWebView` for each visual, each in a container view that the window's composition gives (the one the Browser's pages
//! stand in, `browser::native::Surface`: a layer-backed `NSView` between the window's own drawing and what it lays over it, so a menu of the window is drawn OVER a visual and a view
//! that is cut off by the edge of the list is cut by its container). It is the way of the Browser's native page, and it is there only in a build made for it (the feature `native-browser`);
//! any other build finds no container and no class, and every visual shows its source.
//!
//! What makes it a sandbox, from the outside in:
//! - a store of its own for each view, which writes nothing to disk (`nonPersistentDataStore`): no cookie, no login, no cache and no storage of the person's Browser is in reach, and the
//!   store goes with the view;
//! - no network at all, whatever the page does: the system's own two switches for it are shut on every view (`shut_network`), and they hold for what the page's policy cannot reach, the
//!   connection that the system opens ahead for a hint (`<link rel=preconnect>`) or for a click on a link, before any policy is asked (measured on macOS 15: with the policy alone,
//!   each of the two made a connection to the address it named, and no request);
//! - a navigation delegate that lets exactly one thing happen, the load of the page it was given (`html::Guard`), and refuses and counts everything else: a link, a form, an address, a
//!   frame, a download; a UI delegate that makes no window, opens no file chooser and denies the camera and the microphone;
//! - no file access: the page is a string with no base address, so it has no origin that a file or a server would answer to, and its own policy (`html::POLICY`) shuts every kind of address;
//! - no program and no clipboard: the page's scripts are given a few names taken away before they run (`html::PAGE_SCRIPT`), and the view takes no keyboard and no shortcut and shows no menu;
//! - a script of ours in a world of its own (`html::WATCH_SCRIPT`), which tells the height of the page and that it is alive, and which the page's scripts can neither read nor answer.
//!
//! Every callback of the system lands in `Wire`, which does nothing but put an `Event` in the window's queue: no window code runs inside WebKit's calls. This file could only be checked
//! by building it (a test cannot make a container). What it asks of WebKit is what the headers of macOS 15 say, but for three messages that are not in them, each sent only where the
//! class answers to it: the two switches of the network (a system that answers to neither makes no view, so the wall is never the page's policy alone) and the end of the process of a
//! view that is let go of (without it, a page that spins keeps a core busy after its view was let go of).

use super::html::{self, Ask, Event, Guard, Nav, Verdict, Why};
use super::inline::{Host, Key, Queue};
use crate::browser::native::{Surface, pick as picker};
use block2::{DynBlock, RcBlock};
use gpui_kit::{Bounds, Pixels, Window};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send, sel};
use objc2_foundation::{NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, c_char, c_void};
use std::sync::{Arc, OnceLock};

/// What the decision handlers of WebKit are given: `WKNavigationActionPolicy` and `WKNavigationResponsePolicy` are both these.
const CANCEL: isize = 0;
const ALLOW: isize = 1;
/// `WKPermissionDecisionDeny`.
const DENY: isize = 2;
/// `WKAudiovisualMediaTypeAll`: nothing plays until a person acts on it, and a page has no way to act for a person.
const ALL_MEDIA: usize = usize::MAX;
/// `WKUserScriptInjectionTimeAtDocumentStart`.
const AT_DOCUMENT_START: isize = 0;
/// The name of the world that the watch script runs in: the page's own scripts are in another world.
const WORLD: &str = "cursio-visual";
/// How many containers a window keeps: one for each live view and a little room, so that one that is let go of and one that is made never wait for each other.
const SLOTS_MOST: usize = html::MOST_LIVE + 2;

/// The name of a system class, written as the name it is (`class_name!(NSString)`), as the C string that the runtime asks for. A name is not a text of the window.
macro_rules! class_name {
    ($name:ident) => {
        match CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes()) {
            Ok(name) => name,
            Err(_) => unreachable!(),
        }
    };
}

fn class_named(name: &CStr) -> Result<&'static AnyClass, String> {
    AnyClass::get(name).ok_or_else(|| "the system has no ".to_string() + &name.to_string_lossy())
}

fn ns(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}

/// The words of an `NSString`.
fn text_of(object: &AnyObject) -> String {
    // SAFETY: every object that is read here is an `NSString` (the callers read `absoluteString`, `domain` and the like).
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

/// The address that an `NSURLRequest` goes to (nothing for none).
fn request_address(request: &AnyObject) -> String {
    // SAFETY: the object is an `NSURLRequest`, whose `URL` is an `NSURL` or nothing, and an `NSURL`'s `absoluteString` is an `NSString` or nothing.
    unsafe {
        let url: Option<Retained<AnyObject>> = msg_send![request, URL];
        let Some(url) = url else { return String::new() };
        let text: Option<Retained<AnyObject>> = msg_send![&*url, absoluteString];
        text.as_deref().map(text_of).unwrap_or_default()
    }
}

/// How a navigation action says it began (`WKNavigationType`): a click on a link is 0, a form that was sent is 1 (and 4, sent again); the rest (back, forward, reload, a script, the
/// first load) is not a click and not a form.
fn nav_of(kind: isize) -> Nav {
    match kind {
        0 => Nav::Link,
        1 | 4 => Nav::Form,
        _ => Nav::Other,
    }
}

struct Wires {
    queue: Arc<Queue>,
    key: Key,
    guard: RefCell<Guard>,
    /// The page was loaded: until then its view stays hidden, and the card's own ground shows (a view that is not loaded is white, which in a dark window is a flash).
    loaded: Cell<bool>,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements and `Wire` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "CursioVisualWire"]
    #[ivars = Wires]
    struct Wire;

    unsafe impl NSObjectProtocol for Wire {}

    impl Wire {
        /// A navigation is about to begin: the guard says whether the page may go there. The first one is the load of the page itself and nothing after it is allowed.
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn action(&self, _view: &AnyObject, action: &AnyObject, decision: &DynBlock<dyn Fn(isize)>) {
            decision.call((self.decide(action),));
        }

        /// The answer to a navigation is here: a kind of file that the view would not show is a download, and downloads are refused.
        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        fn response(&self, _view: &AnyObject, response: &AnyObject, decision: &DynBlock<dyn Fn(isize)>) {
            decision.call((self.judge(response),));
        }

        #[unsafe(method(webView:didFinishNavigation:))]
        fn finished(&self, _view: &AnyObject, _navigation: Option<&AnyObject>) {
            self.ivars().loaded.set(true);
            self.tell(Event::Loaded);
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn failed_to_begin(&self, _view: &AnyObject, _navigation: Option<&AnyObject>, error: &AnyObject) {
            self.failed(error);
        }

        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn failed_to_end(&self, _view: &AnyObject, _navigation: Option<&AnyObject>, error: &AnyObject) {
            self.failed(error);
        }

        /// The process that draws the page ended. It is not started again: the card says so and shows the source.
        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn terminated(&self, _view: &AnyObject) {
            self.tell(Event::Crashed);
        }

        /// A page asked for a window of its own (`window.open`, a link with a target): there is none, and it is counted.
        #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        fn new_window(&self, _view: &AnyObject, _configuration: &AnyObject, action: &AnyObject, _features: &AnyObject) -> Option<Retained<AnyObject>> {
            // SAFETY: the action is a `WKNavigationAction`.
            let request: Option<Retained<AnyObject>> = unsafe { msg_send![action, request] };
            let address = request.as_deref().map(request_address).unwrap_or_default();
            self.ask(Ask::Window { url: &address });
            None
        }

        /// A file chooser was asked for: nothing is chosen.
        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        fn chooser(&self, _view: &AnyObject, _parameters: &AnyObject, _frame: &AnyObject, done: &DynBlock<dyn Fn(*mut AnyObject)>) {
            self.ask(Ask::Chooser);
            done.call((std::ptr::null_mut(),));
        }

        /// The camera or the microphone was asked for: denied, and counted.
        #[unsafe(method(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:))]
        fn capture(&self, _view: &AnyObject, _origin: &AnyObject, _frame: &AnyObject, _kind: isize, decision: &DynBlock<dyn Fn(isize)>) {
            self.tell(Event::Refused(Why::Other));
            decision.call((DENY,));
        }

        /// What the watch script said, or the pick script (the handler's name tells which): only a string is read, and of the watch's only one that is one of its own messages is told.
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn said(&self, _controller: &AnyObject, message: &AnyObject) {
            // SAFETY: the message is a `WKScriptMessage`; its body is a property list, and only a string is read; its name is the `NSString` that the handler was added with.
            let (body, name): (Option<Retained<AnyObject>>, Option<Retained<AnyObject>>) = unsafe { (msg_send![message, body], msg_send![message, name]) };
            let (Some(body), Ok(string)) = (body, class_named(class_name!(NSString))) else { return };
            // SAFETY: `isKindOfClass:` is NSObject's own.
            let is_string: Bool = unsafe { msg_send![&*body, isKindOfClass: string] };
            if !is_string.as_bool() {
                return;
            }
            let text = text_of(&body);
            if name.as_deref().map(text_of).as_deref() == Some(picker::HANDLER) {
                if text.len() <= html::MOST_PICK {
                    self.tell(Event::Picked(text));
                }
            } else if let Some(event) = html::from_page(&text) {
                self.tell(event);
            }
        }
    }
);

impl Wire {
    fn new(queue: Arc<Queue>, key: Key) -> Retained<Wire> {
        let this = Wire::alloc().set_ivars(Wires { queue, key, guard: RefCell::new(Guard::default()), loaded: Cell::new(false) });
        // SAFETY: `NSObject`'s `init` is its designated initializer.
        unsafe { msg_send![super(this), init] }
    }

    fn tell(&self, event: Event) {
        self.ivars().queue.push(self.ivars().key, event);
    }

    /// What the guard says of an ask, and a refusal is told. True when it was allowed.
    fn ask(&self, ask: Ask) -> bool {
        let verdict = self.ivars().guard.borrow_mut().decide(ask);
        match verdict {
            Verdict::Allow => true,
            Verdict::Refuse(why) => {
                self.tell(Event::Refused(why));
                false
            }
        }
    }

    /// What is done with a navigation, by where it goes and how it began.
    fn decide(&self, action: &AnyObject) -> isize {
        // SAFETY: the action is a `WKNavigationAction`; `targetFrame` is nothing for a new window, and `shouldPerformDownload` is asked only when the system has it.
        let (request, frame, kind, download) = unsafe {
            let request: Option<Retained<AnyObject>> = msg_send![action, request];
            let frame: Option<Retained<AnyObject>> = msg_send![action, targetFrame];
            let kind: isize = msg_send![action, navigationType];
            let download = if responds(action, sel!(shouldPerformDownload)) {
                let yes: Bool = msg_send![action, shouldPerformDownload];
                yes.as_bool()
            } else {
                false
            };
            (request, frame, kind, download)
        };
        let address = request.as_deref().map(request_address).unwrap_or_default();
        let nav = nav_of(kind);
        let allowed = if download {
            self.ask(Ask::Download)
        } else {
            match &frame {
                // A window of its own is asked for by a link with a target or a script; a click on a link is a click, whichever frame it goes to.
                None if nav == Nav::Other => self.ask(Ask::Window { url: &address }),
                None => self.ask(Ask::Navigate { url: &address, nav, main: false }),
                Some(frame) => {
                    // SAFETY: the frame is a `WKFrameInfo`.
                    let main: Bool = unsafe { msg_send![&**frame, isMainFrame] };
                    self.ask(Ask::Navigate { url: &address, nav, main: main.as_bool() })
                }
            }
        };
        if allowed { ALLOW } else { CANCEL }
    }

    /// What is done with the answer to a navigation: shown when the view can show it, and refused as a download when it cannot.
    fn judge(&self, response: &AnyObject) -> isize {
        // SAFETY: the object is a `WKNavigationResponse`.
        let shown: Bool = unsafe { msg_send![response, canShowMIMEType] };
        if shown.as_bool() {
            return ALLOW;
        }
        self.ask(Ask::Download);
        CANCEL
    }

    /// A page did not load: the card is told why, and shows the source.
    fn failed(&self, error: &AnyObject) {
        // SAFETY: the object is an `NSError`.
        let (code, domain, why) = unsafe {
            let code: isize = msg_send![error, code];
            let domain: Option<Retained<AnyObject>> = msg_send![error, domain];
            let why: Option<Retained<AnyObject>> = msg_send![error, localizedDescription];
            (code, domain.as_deref().map(text_of).unwrap_or_default(), why.as_deref().map(text_of).unwrap_or_default())
        };
        // Stopped by a decision that said no (-999, and WebKit's own 102, "frame load interrupted"): nothing failed.
        if code == -999 || (domain == "WebKitErrorDomain" && code == 102) {
            return;
        }
        self.tell(Event::Failed(crate::graphemes::head(why.trim(), 120).to_string()));
    }
}

extern "C" fn takes_no_keyboard(_this: &AnyObject, _cmd: Sel) -> Bool {
    Bool::NO
}

extern "C" fn takes_no_shortcut(_this: &AnyObject, _cmd: Sel, _event: &AnyObject) -> Bool {
    Bool::NO
}

extern "C" fn shows_no_menu(_this: &AnyObject, _cmd: Sel, _event: &AnyObject) -> Option<&'static AnyObject> {
    None
}

/// The class of the visuals' web view: WebKit's own, which takes no keyboard (a click in a visual does not move the keyboard from the Thread to it), no shortcut (a person's
/// copy or paste is the Thread's) and shows no menu (its items reload and open things).
fn view_class() -> Result<&'static AnyClass, String> {
    static MADE: OnceLock<Option<&'static AnyClass>> = OnceLock::new();
    let made = MADE.get_or_init(|| {
        let web = AnyClass::get(class_name!(WKWebView))?;
        let mut builder = ClassBuilder::new(class_name!(CursioVisualWebView), web)?;
        // SAFETY: each method answers what the selector of the same name answers in `NSView` and `NSResponder` (a Bool, a Bool, a menu or nothing), with the arguments they have.
        unsafe {
            builder.add_method(sel!(acceptsFirstResponder), takes_no_keyboard as extern "C" fn(_, _) -> _);
            builder.add_method(sel!(performKeyEquivalent:), takes_no_shortcut as extern "C" fn(_, _, _) -> _);
            builder.add_method(sel!(menuForEvent:), shows_no_menu as extern "C" fn(_, _, _) -> _);
        }
        Some(builder.register())
    });
    made.ok_or_else(|| "the web view could not be made".to_string())
}

/// One container of the window's composition, and which visual stands in it.
struct Slot {
    surface: Surface,
    container: Retained<AnyObject>,
    used: Option<Key>,
}

/// One visual's view.
struct View {
    slot: usize,
    web: Retained<AnyObject>,
    wire: Retained<Wire>,
    /// The content controller that holds the scripts and the handler, kept so that it can be emptied: it holds the wire, and the wire's view holds it.
    controller: Retained<AnyObject>,
    /// What the web view was last placed at (x, y, width, height), so that a frame that changes nothing sends nothing.
    placed: Cell<[f64; 4]>,
    hidden: Cell<bool>,
}

/// The views of the visuals of one window.
pub(crate) struct Views {
    queue: Arc<Queue>,
    class: &'static AnyClass,
    world: Retained<AnyObject>,
    page_world: Retained<AnyObject>,
    slots: RefCell<Vec<Slot>>,
    views: RefCell<HashMap<Key, View>>,
    /// The visuals that were placed since the last `settle`.
    placed: RefCell<HashSet<Key>>,
}

impl Views {
    /// The host for `window`, or why there cannot be one: a build with no layers in the window, a Mac without WebKit's classes, a window that holds no container.
    pub(crate) fn new(window: &Window, queue: Arc<Queue>) -> Result<Views, String> {
        if !crate::browser::native::caps().composition {
            return Err(tr!("This window cannot show a web view").to_string());
        }
        let class = view_class()?;
        // SAFETY: plain messages to WebKit classes that were found by name; each answer is checked.
        let (world, page_world) = unsafe {
            let worlds = class_named(class_name!(WKContentWorld))?;
            let world: Option<Retained<AnyObject>> = msg_send![worlds, worldWithName: &*ns(WORLD)];
            let page_world: Option<Retained<AnyObject>> = msg_send![worlds, pageWorld];
            (world.ok_or_else(|| "the world of the watch could not be made".to_string())?, page_world.ok_or_else(|| "the page's own world was not found".to_string())?)
        };
        let views = Views { queue, class, world, page_world, slots: RefCell::new(Vec::new()), views: RefCell::new(HashMap::new()), placed: RefCell::new(HashSet::new()) };
        // The first container is made now: a window that cannot hold one says so at once, and every visual keeps its source.
        let first = views.new_slot(window)?;
        views.slots.borrow_mut().push(first);
        Ok(views)
    }

    fn new_slot(&self, window: &Window) -> Result<Slot, String> {
        let (surface, pointer) = Surface::new(window)?;
        // SAFETY: the pointer is the container's `NSView`, which `surface` keeps alive; it is retained once more so that it outlives any order of drops.
        let container = unsafe { Retained::retain(pointer as *mut AnyObject) }.ok_or_else(|| "the native view is empty".to_string())?;
        Ok(Slot { surface, container, used: None })
    }

    /// A container that no visual stands in, or a new one while the window has fewer than it may have.
    fn free_slot(&self, window: &Window) -> Result<usize, String> {
        let free = self.slots.borrow().iter().position(|slot| slot.used.is_none());
        if let Some(free) = free {
            return Ok(free);
        }
        if self.slots.borrow().len() >= SLOTS_MOST {
            return Err("too many visuals are alive at once".to_string());
        }
        let slot = self.new_slot(window)?;
        let mut slots = self.slots.borrow_mut();
        slots.push(slot);
        Ok(slots.len() - 1)
    }

    /// A script that is run in `world` before the page's own, in the main frame only.
    fn add_script(controller: &AnyObject, source: &str, world: &AnyObject) -> Result<(), String> {
        let scripts = class_named(class_name!(WKUserScript))?;
        // SAFETY: `WKUserScript`'s designated initializer, with the arguments its header says; the controller is a `WKUserContentController`.
        unsafe {
            let allocated: Allocated<AnyObject> = msg_send![scripts, alloc];
            let script: Option<Retained<AnyObject>> =
                msg_send![allocated, initWithSource: &*ns(source), injectionTime: AT_DOCUMENT_START, forMainFrameOnly: Bool::YES, inContentWorld: world];
            let script = script.ok_or_else(|| "a script of the view could not be made".to_string())?;
            let _: () = msg_send![controller, addUserScript: &*script];
        }
        Ok(())
    }

    /// Shuts the network of a view with the system's own two switches for it: loads from the network off (`_setLoadsFromNetwork:`) and no host that may be loaded (`_setAllowedNetworkHosts:`
    /// with an empty set). The process that does the network holds to them for everything a page can start, and not only for what it asks for, which the page's policy refuses too:
    /// also for the connection that is opened ahead of a request, for a hint or for a click on a link, which comes before any policy is asked. The messages are not in the headers, so each
    /// is sent only where the configuration answers to it, and a system that answers to neither makes no view: the wall is never left to the page's policy alone.
    fn shut_network(configuration: &AnyObject) -> Result<(), String> {
        let mut shut = 0;
        // SAFETY: `respondsToSelector:` is asked before each message; `_setLoadsFromNetwork:` is given a BOOL and `_setAllowedNetworkHosts:` an `NSSet` of host names, which is empty.
        unsafe {
            if responds(configuration, sel!(_setLoadsFromNetwork:)) {
                let _: () = msg_send![configuration, _setLoadsFromNetwork: Bool::NO];
                shut += 1;
            }
            if responds(configuration, sel!(_setAllowedNetworkHosts:)) {
                let none: Retained<AnyObject> = msg_send![class_named(class_name!(NSSet))?, new];
                let _: () = msg_send![configuration, _setAllowedNetworkHosts: &*none];
                shut += 1;
            }
        }
        if shut == 0 {
            return Err("the system has no way to shut the network of a view".to_string());
        }
        Ok(())
    }

    /// Makes the web view of a visual in the container `slot`, hidden, and begins to load `page`.
    fn make(&self, key: Key, page: &html::Page, slot: usize) -> Result<View, String> {
        let wire = Wire::new(self.queue.clone(), key);
        // SAFETY: plain messages to WebKit classes that exist (the container was made, so WebKit is there) with the arguments their headers say.
        let (web, controller) = unsafe {
            let configuration: Retained<AnyObject> = msg_send![class_named(class_name!(WKWebViewConfiguration))?, new];
            let store: Option<Retained<AnyObject>> = msg_send![class_named(class_name!(WKWebsiteDataStore))?, nonPersistentDataStore];
            let store = store.ok_or_else(|| "a store for the view could not be made".to_string())?;
            let _: () = msg_send![&*configuration, setWebsiteDataStore: &*store];
            let _: () = msg_send![&*configuration, setMediaTypesRequiringUserActionForPlayback: ALL_MEDIA];
            Self::shut_network(&configuration)?;
            let controller: Option<Retained<AnyObject>> = msg_send![&*configuration, userContentController];
            let controller = controller.ok_or_else(|| "the view has no place for its scripts".to_string())?;
            Self::add_script(&controller, html::PAGE_SCRIPT, &self.page_world)?;
            Self::add_script(&controller, html::WATCH_SCRIPT, &self.world)?;
            let _: () = msg_send![&*controller, addScriptMessageHandler: &*wire, contentWorld: &*self.world, name: &*ns(html::HANDLER)];
            // The pick of an element (`comment`) talks to the window by a handler of its own, in the same world: the page's scripts are in another one and have neither.
            let _: () = msg_send![&*controller, addScriptMessageHandler: &*wire, contentWorld: &*self.world, name: &*ns(picker::HANDLER)];
            let allocated: Allocated<AnyObject> = msg_send![self.class, alloc];
            let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
            let web: Retained<AnyObject> = msg_send![allocated, initWithFrame: frame, configuration: &*configuration];
            let _: () = msg_send![&*web, setNavigationDelegate: &*wire];
            let _: () = msg_send![&*web, setUIDelegate: &*wire];
            let _: () = msg_send![&*web, setAllowsBackForwardNavigationGestures: Bool::NO];
            let _: () = msg_send![&*web, setAllowsMagnification: Bool::NO];
            // A press that is held on a link would show a preview of it, which loads the page.
            let _: () = msg_send![&*web, setAllowsLinkPreview: Bool::NO];
            // It is put by `place` and does not follow its container by itself.
            let _: () = msg_send![&*web, setAutoresizingMask: 0usize];
            let _: () = msg_send![&*web, setHidden: Bool::YES];
            (web, controller)
        };
        let view = View { slot, web, wire, controller, placed: Cell::new([f64::NAN; 4]), hidden: Cell::new(true) };
        {
            let slots = self.slots.borrow();
            let Some(held) = slots.get(slot) else { return Err("the container was lost".to_string()) };
            // SAFETY: `addSubview:` is the container's own, and the web view is a view.
            let _: () = unsafe { msg_send![&*held.container, addSubview: &*view.web] };
        }
        // SAFETY: `loadHTMLString:baseURL:` is given a string and no base address (the page has no origin that anything would answer to); its answer, the navigation, is not needed.
        let _: Option<Retained<AnyObject>> = unsafe { msg_send![&*view.web, loadHTMLString: &*ns(&page.document), baseURL: None::<&AnyObject>] };
        Ok(view)
    }

    /// Lets go of a view in the order that the system wants: the delegates and the handler first, then the process that drew the page is ended, then the view, then the container is free.
    /// A view that is let go of is one that nobody looks at, and letting go of it does not end a page that spins (measured on macOS 15: the process went on at a whole core), so the
    /// process is ended where the view answers to the message that does it; each view has a store of its own and so a process of its own, and nothing else goes with it.
    fn let_go(&self, view: View) {
        // SAFETY: undoing what `make` did, on the same objects.
        unsafe {
            let _: () = msg_send![&*view.web, setNavigationDelegate: None::<&AnyObject>];
            let _: () = msg_send![&*view.web, setUIDelegate: None::<&AnyObject>];
            let _: () = msg_send![&*view.web, stopLoading];
            let _: () = msg_send![&*view.controller, removeScriptMessageHandlerForName: &*ns(html::HANDLER), contentWorld: &*self.world];
            let _: () = msg_send![&*view.controller, removeScriptMessageHandlerForName: &*ns(picker::HANDLER), contentWorld: &*self.world];
            let _: () = msg_send![&*view.controller, removeAllUserScripts];
            if responds(&view.web, sel!(_killWebContentProcessAndResetState)) {
                let _: () = msg_send![&*view.web, _killWebContentProcessAndResetState];
            }
            let _: () = msg_send![&*view.web, removeFromSuperview];
        }
        if let Some(slot) = self.slots.borrow_mut().get_mut(view.slot) {
            slot.surface.hide();
            slot.used = None;
        }
        // The wire is let go of with the view, and the process that drew the page goes with the last of its views.
        drop(view.wire);
    }
}

impl Host for Views {
    fn open(&self, window: &Window, key: Key, page: &html::Page) -> Result<(), String> {
        if self.views.borrow().contains_key(&key) {
            return Ok(());
        }
        let slot = self.free_slot(window)?;
        let view = self.make(key, page, slot)?;
        if let Some(held) = self.slots.borrow_mut().get_mut(slot) {
            held.used = Some(key);
        }
        self.views.borrow_mut().insert(key, view);
        Ok(())
    }

    fn place(&self, window: &Window, key: Key, body: Bounds<Pixels>, visible: Bounds<Pixels>) {
        let views = self.views.borrow();
        let Some(view) = views.get(&key) else { return };
        let slots = self.slots.borrow();
        let Some(slot) = slots.get(view.slot) else { return };
        if !slot.surface.show(window, visible) {
            return;
        }
        self.placed.borrow_mut().insert(key);
        // The container is the part that is not cut off, and the web view is as big as the whole place and stands where it is, so that the container cuts it as it cuts the card.
        let to = |from: Pixels| f64::from(f32::from(from));
        let (shift_x, shift_y) = (to(body.origin.x - visible.origin.x), to(body.origin.y - visible.origin.y));
        // SAFETY: `isFlipped` is the view's own: a container whose origin is at the top is told from one whose origin is at the bottom, which is what AppKit's views are by default.
        let flipped: Bool = unsafe { msg_send![&*slot.container, isFlipped] };
        let y = if flipped.as_bool() { shift_y } else { to(visible.size.height) - shift_y - to(body.size.height) };
        let at = [shift_x, y, to(body.size.width), to(body.size.height)];
        // SAFETY: `setFrame:` and `setHidden:` are the view's own.
        unsafe {
            if view.placed.get() != at {
                view.placed.set(at);
                let _: () = msg_send![&*view.web, setFrame: NSRect::new(NSPoint::new(at[0], at[1]), NSSize::new(at[2], at[3]))];
            }
            let hide = !view.wire.ivars().loaded.get();
            if view.hidden.get() != hide {
                view.hidden.set(hide);
                let _: () = msg_send![&*view.web, setHidden: Bool::new(hide)];
            }
        }
    }

    fn settle(&self, _window: &Window) {
        let placed = std::mem::take(&mut *self.placed.borrow_mut());
        for slot in self.slots.borrow().iter() {
            if !slot.used.is_some_and(|key| placed.contains(&key)) {
                slot.surface.hide();
            }
        }
    }

    fn close(&self, key: Key) {
        let removed = self.views.borrow_mut().remove(&key);
        if let Some(view) = removed {
            self.let_go(view);
        }
    }

    fn take(&self) -> Vec<(Key, Event)> {
        self.queue.take()
    }

    fn script(&self, key: Key, source: &str) {
        let views = self.views.borrow();
        let Some(view) = views.get(&key) else { return };
        // SAFETY: `evaluateJavaScript:inFrame:inContentWorld:completionHandler:` with no frame (the page's main one) and no handler, in the world of the watch, which the page's scripts cannot reach.
        let _: () = unsafe {
            msg_send![&*view.web, evaluateJavaScript: &*ns(source), inFrame: None::<&AnyObject>, inContentWorld: &*self.world, completionHandler: None::<&DynBlock<dyn Fn(*mut AnyObject, *mut AnyObject)>>]
        };
    }

    fn snapshot(&self, key: Key, rect: [f64; 4]) {
        let views = self.views.borrow();
        let Some(view) = views.get(&key) else {
            self.queue.push(key, Event::Shot(None));
            return;
        };
        let queue = self.queue.clone();
        // WebKit calls this on the main thread, once: the picture is turned into a PNG there and put in the queue, which wakes the window.
        let done = RcBlock::new(move |image: *mut AnyObject, _error: *mut AnyObject| {
            queue.push(key, Event::Shot(png_of(image)));
        });
        let asked = (|| -> Result<(), String> {
            // SAFETY: `WKSnapshotConfiguration` is made with `new` and given a rect (in the view's own points, from its top left corner, as the header says); with no width given the picture is as
            // wide as the rect in points, which the screen's own scale makes as many pixels as it has for a point. The web view copies the block.
            unsafe {
                let configuration: Retained<AnyObject> = msg_send![class_named(class_name!(WKSnapshotConfiguration))?, new];
                let _: () = msg_send![&*configuration, setRect: NSRect::new(NSPoint::new(rect[0], rect[1]), NSSize::new(rect[2], rect[3]))];
                let _: () = msg_send![&*view.web, takeSnapshotWithConfiguration: &*configuration, completionHandler: &*done];
            }
            Ok(())
        })();
        if asked.is_err() {
            self.queue.push(key, Event::Shot(None));
        }
    }
}

/// The PNG of what a snapshot gave (an `NSImage`), or nothing for no image or one that cannot be made into one.
fn png_of(image: *mut AnyObject) -> Option<Vec<u8>> {
    // SAFETY: the image is an `NSImage` or null (`as_ref` tells which); `TIFFRepresentation`, `imageRepWithData:`, `representationUsingType:properties:` (4 is `NSBitmapImageFileTypePNG`)
    // and `length` and `bytes` of the `NSData` are each the class's own, and each answer is checked before it is used; the bytes are copied before the data is let go of.
    unsafe {
        let image = image.as_ref()?;
        let tiff: Option<Retained<AnyObject>> = msg_send![image, TIFFRepresentation];
        let reps = class_named(class_name!(NSBitmapImageRep)).ok()?;
        let rep: Option<Retained<AnyObject>> = msg_send![reps, imageRepWithData: &*tiff?];
        let none: Retained<AnyObject> = msg_send![class_named(class_name!(NSDictionary)).ok()?, new];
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

impl Drop for Views {
    fn drop(&mut self) {
        let keys: Vec<Key> = self.views.borrow().keys().copied().collect();
        for key in keys {
            self.close(key);
        }
    }
}

// The real web view of the system against the pages a hostile visual would be (it does nothing unless `CURSIO_REAL_VIEW` is set: it needs a Mac and a window server, and it does its checks in a process of its own, on the main thread).
#[cfg(all(test, target_os = "macos", not(feature = "native-browser")))]
mod real_tests;
