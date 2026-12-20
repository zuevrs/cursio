//! Stand-ins for the objects of the web view's runtime, for the tests of this folder. No test starts the runtime (that is a process, and a window run is for a scratch world), and a COM object cannot be
//! made here with `#[implement]` (the macro names the crate `windows_core`, which Cursio does not depend on: the only objects that are made are the handlers of the binding crate), so an object is made by
//! hand: a block of memory whose first word points at the table of the interface's functions, which is all that a COM object is.

use super::super::{Event, Events};
use futures::channel::mpsc::UnboundedReceiver;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::MaybeUninit;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_MOUSE_EVENT_KIND, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS, COREWEBVIEW2_MOVE_FOCUS_REASON, COREWEBVIEW2_PHYSICAL_KEY_STATUS, COREWEBVIEW2_POINTER_EVENT_KIND,
    ICoreWebView2AcceleratorKeyPressedEventArgs, ICoreWebView2AcceleratorKeyPressedEventArgs_Vtbl, ICoreWebView2AcceleratorKeyPressedEventHandler, ICoreWebView2CompositionController,
    ICoreWebView2CompositionController2_Vtbl, ICoreWebView2CompositionController3, ICoreWebView2CompositionController3_Vtbl, ICoreWebView2CompositionController_Vtbl, ICoreWebView2Controller, ICoreWebView2Controller_Vtbl, ICoreWebView2CursorChangedEventHandler, ICoreWebView2Environment, ICoreWebView2Environment_Vtbl,
    ICoreWebView2, ICoreWebView2_Vtbl, ICoreWebView2CallDevToolsProtocolMethodCompletedHandler, ICoreWebView2DevToolsProtocolEventReceivedEventArgs,
    ICoreWebView2DevToolsProtocolEventReceivedEventArgs_Vtbl, ICoreWebView2DevToolsProtocolEventReceivedEventHandler, ICoreWebView2DevToolsProtocolEventReceiver, ICoreWebView2DevToolsProtocolEventReceiver_Vtbl,
    ICoreWebView2AddScriptToExecuteOnDocumentCreatedCompletedHandler, ICoreWebView2ExecuteScriptCompletedHandler, ICoreWebView2WebMessageReceivedEventArgs, ICoreWebView2WebMessageReceivedEventArgs_Vtbl,
    ICoreWebView2WebMessageReceivedEventHandler,
};
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL, E_POINTER, HWND, POINT, POINTL, RECT, S_OK};
use windows::Win32::System::Com::{FORMATETC, IDataObject, IDataObject_Vtbl, STGMEDIUM};
use windows::Win32::System::Ole::{DROPEFFECT, IDropTarget, IDropTarget_Vtbl};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::WindowsAndMessaging::HCURSOR;
use windows::core::{BOOL, GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, PWSTR};

/// The queue that the handlers fill and the wakes that the window is given, as the window makes them for a host: the events, and the receiver of the wakes (a wake that is read there is one that the window would
/// have had).
pub(super) fn listening() -> (Arc<Events>, UnboundedReceiver<()>) {
    let (wake, woken) = futures::channel::mpsc::unbounded::<()>();
    (Events::new(wake), woken)
}

/// The reason that an event gives for the web view being down: the one place that a test reads it, and that a kind of event that is added to `Event` is to be given a word in. An event that is no end of the web view
/// says so in words, so that a test that reads the reason of one fails by what it says and not by a panic.
pub(super) fn why_down(event: &Event) -> &str {
    match event {
        Event::Down { why } => why,
        Event::Made { .. } => "(a page was made, which is no end of the web view)",
        Event::Pressed => "(the mouse went down on a page, which is no end of the web view)",
        Event::Cursor => "(the cursor that is shown may be another, which is no end of the web view)",
        Event::Page { .. } => "(a page changed, which is no end of the web view)",
        Event::Refused { .. } => "(a page refused something, which is no end of the web view)",
        Event::NewTab { .. } => "(a page asked for a window, which is no end of the web view)",
        Event::Found { .. } => "(a search in a page ended, which is no end of the web view)",
        Event::Crashed { .. } => "(a page was loaded again after its process ended, which is no end of the web view)",
        Event::Cleared | Event::NotCleared { .. } => "(what the pages kept was cleared, or not, which is no end of the web view)",
        Event::Chord(_) | Event::Act(_) => "(a key that the window keeps from the page, which is no end of the web view)",
        Event::Script { .. } => "(the script of the pick or of the record said something, which is no end of the web view)",
        Event::RecordLost { .. } => "(the record that was put in a page went with it, which is no end of the web view)",
    }
}

/// What the environment's table points at: the count of the references to it and what it says of itself.
#[repr(C)]
struct Environment {
    /// Read by COM, never by this file.
    _vtable: &'static ICoreWebView2Environment_Vtbl,
    count: AtomicU32,
    version: String,
    released: Arc<AtomicBool>,
}

static ENVIRONMENT: ICoreWebView2Environment_Vtbl = ICoreWebView2Environment_Vtbl {
    base__: IUnknown_Vtbl { QueryInterface: query, AddRef: add_ref, Release: release },
    CreateCoreWebView2Controller: make_a_controller,
    CreateWebResourceResponse: make_a_response,
    BrowserVersionString: browser_version,
    add_NewBrowserVersionAvailable: listen,
    remove_NewBrowserVersionAvailable: stop_listening,
};

/// An environment that says its version is `version` and answers nothing else, and the flag that is set when the last reference to it is let go of (the object is then freed).
pub(super) fn environment(version: &str) -> (ICoreWebView2Environment, Arc<AtomicBool>) {
    let released = Arc::new(AtomicBool::new(false));
    let object = Box::new(Environment { _vtable: &ENVIRONMENT, count: AtomicU32::new(1), version: version.to_string(), released: released.clone() });
    // SAFETY: the block starts with the pointer to the table of the interface, as a COM object does, and it is given with the one reference that `count` says it has; `release` frees it at the end of its last.
    (unsafe { ICoreWebView2Environment::from_raw(Box::into_raw(object).cast()) }, released)
}

unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, object: *mut *mut c_void) -> HRESULT {
    if iid.is_null() || object.is_null() {
        return E_POINTER;
    }
    // SAFETY: both pointers are the caller's, and neither is null.
    let (iid, object) = unsafe { (&*iid, &mut *object) };
    if *iid == IUnknown::IID || *iid == ICoreWebView2Environment::IID {
        // SAFETY: `this` is the block that `environment` made, which is there while a reference to it is.
        unsafe { add_ref(this) };
        *object = this;
        S_OK
    } else {
        *object = std::ptr::null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    // SAFETY: as in `query`.
    unsafe { &*this.cast::<Environment>() }.count.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    // SAFETY: as in `query`.
    let left = unsafe { &*this.cast::<Environment>() }.count.fetch_sub(1, Ordering::AcqRel) - 1;
    if left == 0 {
        // SAFETY: that was the last reference, so nothing else reads the block, which `environment` made with a `Box`.
        let gone = unsafe { Box::from_raw(this.cast::<Environment>()) };
        gone.released.store(true, Ordering::Release);
    }
    left
}

unsafe extern "system" fn browser_version(this: *mut c_void, version: *mut PWSTR) -> HRESULT {
    if version.is_null() {
        return E_POINTER;
    }
    // SAFETY: as in `query`; `version` is the caller's and is not null. The text is allocated as the runtime allocates its own, for the caller to free.
    unsafe { *version = webview2_com::pwstr_from_str(&(*this.cast::<Environment>()).version) };
    S_OK
}

unsafe extern "system" fn make_a_controller(_this: *mut c_void, _parent: HWND, _handler: *mut c_void) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn make_a_response(_this: *mut c_void, _content: *mut c_void, _status: i32, _reason: windows::core::PCWSTR, _headers: windows::core::PCWSTR, _response: *mut *mut c_void) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn listen(_this: *mut c_void, _handler: *mut c_void, _token: *mut i64) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn stop_listening(_this: *mut c_void, _token: i64) -> HRESULT {
    E_NOTIMPL
}

/// One `SendMouseInput` as the stand-in keeps it: the kind, the keys, the data, and the point's x and y.
pub(super) type Sent = (i32, i32, u32, i32, i32);

/// What a page's composition controller (the stand-in made by `composition`) was sent and how it is told to answer: shared by the object and the test that made it.
#[derive(Default)]
pub(super) struct Controlled {
    /// Each `SendMouseInput` that it took, in order.
    pub mouse: Mutex<Vec<Sent>>,
    /// Set to have `SendMouseInput` refused, as a controller that is closing does.
    pub refuses: AtomicBool,
    /// The number that `SystemCursorId` answers with: the cursor that the page asks for now.
    pub cursor: AtomicU32,
    /// Set to have `SystemCursorId` answer a failure instead of the number.
    pub cursor_unreadable: AtomicBool,
    /// The handler that `add_CursorChanged` was given, with the registration that it answered, until `remove_CursorChanged` takes that back.
    pub listener: RefCell<Option<(i64, ICoreWebView2CursorChangedEventHandler)>>,
    /// Set to have `add_CursorChanged` refused.
    pub listening_refused: AtomicBool,
    /// Each registration that `remove_CursorChanged` was told to take back, in order (a number that was not given out is refused).
    pub taken_back: Mutex<Vec<i64>>,
    /// Each step of a drag that the page took (`DragEnter`, `DragOver`, `DragLeave`, `Drop`), in order, as words: `enter 250,185 keys 0x1 data <the object's address> allowed 0x7`.
    pub drags: Mutex<Vec<String>>,
    /// The effect that the page answers the steps of a drag with: what `DragEnter`, `DragOver` and `Drop` write to their effect.
    pub drag_effect: AtomicU32,
    /// Set to have the steps of a drag refused.
    pub drag_refused: AtomicBool,
}

/// The registration that the first `add_CursorChanged` answers: the system's own are other numbers, and a test that takes back the wrong one is refused.
pub(super) const FIRST_REGISTRATION: i64 = 4096;

impl Controlled {
    /// The page asks for the cursor `id` from now on, and its event is raised, as the system does: the handler that is registered is called with the controller as its sender. Whether there was a handler to call
    /// (an event that nobody listens to is raised to nobody), and what it answered the system.
    pub(super) fn ask_for(&self, composition: &ICoreWebView2CompositionController, id: u32) -> Option<windows::core::Result<()>> {
        self.cursor.store(id, Ordering::Relaxed);
        // The handler is cloned out, so that nothing of the stand-in is borrowed while the handler runs (it may call the controller back).
        let handler = self.listener.borrow().as_ref().map(|(_, handler)| handler.clone())?;
        // SAFETY: the handler and the controller are live objects; this is the call that the system makes when the cursor that a page asks for changes.
        Some(unsafe { handler.Invoke(composition, None::<&IUnknown>) })
    }
}

/// What the composition controller's table points at: the count of the references to it and what it was told.
#[repr(C)]
struct Composition {
    /// Read by COM, never by this file.
    _vtable: &'static ICoreWebView2CompositionController3_Vtbl,
    count: AtomicU32,
    seen: Rc<Controlled>,
}

/// The table of the third version of the interface, which begins with the first version's: the one object answers for both, as the runtime's does.
static COMPOSITION: ICoreWebView2CompositionController3_Vtbl = ICoreWebView2CompositionController3_Vtbl {
    base__: ICoreWebView2CompositionController2_Vtbl {
        base__: ICoreWebView2CompositionController_Vtbl {
            base__: IUnknown_Vtbl { QueryInterface: query_composition, AddRef: add_ref_composition, Release: release_composition },
            RootVisualTarget: no_visual,
            SetRootVisualTarget: no_target,
            SendMouseInput: take_mouse,
            SendPointerInput: no_pointer,
            Cursor: no_cursor,
            SystemCursorId: say_cursor_id,
            add_CursorChanged: take_listener,
            remove_CursorChanged: take_back_listener,
        },
        AutomationProvider: no_provider,
    },
    DragEnter: take_drag_enter,
    DragLeave: take_drag_leave,
    DragOver: take_drag_over,
    Drop: take_drop,
};

/// A composition controller that takes the mouse it is sent, says the cursor that it is told the page asks for, keeps the handler of the changes of cursor, and writes all of it in the `Controlled` that comes with
/// it; it answers nothing else.
pub(super) fn composition() -> (ICoreWebView2CompositionController, Rc<Controlled>) {
    let seen = Rc::new(Controlled::default());
    let object = Box::new(Composition { _vtable: &COMPOSITION, count: AtomicU32::new(1), seen: seen.clone() });
    // SAFETY: the block starts with the pointer to the table of the interface, as a COM object does, and it is given with the one reference that `count` says it has; `release_composition` frees it at the end of its last.
    (unsafe { ICoreWebView2CompositionController::from_raw(Box::into_raw(object).cast()) }, seen)
}

unsafe extern "system" fn query_composition(this: *mut c_void, iid: *const GUID, object: *mut *mut c_void) -> HRESULT {
    if iid.is_null() || object.is_null() {
        return E_POINTER;
    }
    // SAFETY: both pointers are the caller's, and neither is null.
    let (iid, object) = unsafe { (&*iid, &mut *object) };
    if *iid == IUnknown::IID || *iid == ICoreWebView2CompositionController::IID || *iid == ICoreWebView2CompositionController3::IID {
        // SAFETY: `this` is the block that `composition` made, which is there while a reference to it is.
        unsafe { add_ref_composition(this) };
        *object = this;
        S_OK
    } else {
        *object = std::ptr::null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn add_ref_composition(this: *mut c_void) -> u32 {
    // SAFETY: as in `query_composition`.
    unsafe { &*this.cast::<Composition>() }.count.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn release_composition(this: *mut c_void) -> u32 {
    // SAFETY: as in `query_composition`.
    let left = unsafe { &*this.cast::<Composition>() }.count.fetch_sub(1, Ordering::AcqRel) - 1;
    if left == 0 {
        // SAFETY: that was the last reference, so nothing else reads the block, which `composition` made with a `Box`.
        drop(unsafe { Box::from_raw(this.cast::<Composition>()) });
    }
    left
}

unsafe extern "system" fn take_mouse(this: *mut c_void, kind: COREWEBVIEW2_MOUSE_EVENT_KIND, keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS, data: u32, point: POINT) -> HRESULT {
    // SAFETY: as in `query_composition`.
    let seen = &unsafe { &*this.cast::<Composition>() }.seen;
    if let Ok(mut taken) = seen.mouse.lock() {
        taken.push((kind.0, keys.0, data, point.x, point.y));
    }
    if seen.refuses.load(Ordering::Relaxed) { E_FAIL } else { S_OK }
}

unsafe extern "system" fn no_visual(_this: *mut c_void, _visual: *mut *mut c_void) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_target(_this: *mut c_void, _visual: *mut c_void) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_pointer(_this: *mut c_void, _kind: COREWEBVIEW2_POINTER_EVENT_KIND, _info: *mut c_void) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_cursor(_this: *mut c_void, _cursor: *mut HCURSOR) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_provider(_this: *mut c_void, _provider: *mut *mut c_void) -> HRESULT {
    E_NOTIMPL
}

/// Writes one step of a drag in the record, and answers it: refused where the stand-in is told to refuse, else with the effect that it is told the page answers with (written to `effect`, where there is one).
fn take_drag(this: *mut c_void, step: String, effect: *mut u32) -> HRESULT {
    // SAFETY: as in `query_composition`.
    let seen = &unsafe { &*this.cast::<Composition>() }.seen;
    // SAFETY: `effect` is the caller's, and is read only where it is not null.
    let allowed = if effect.is_null() { String::new() } else { format!(" allowed {:#x}", unsafe { *effect }) };
    if let Ok(mut taken) = seen.drags.lock() {
        taken.push(format!("{step}{allowed}"));
    }
    if seen.drag_refused.load(Ordering::Relaxed) {
        return E_FAIL;
    }
    if !effect.is_null() {
        // SAFETY: as above.
        unsafe { *effect = seen.drag_effect.load(Ordering::Relaxed) };
    }
    S_OK
}

unsafe extern "system" fn take_drag_enter(this: *mut c_void, data: *mut c_void, keys: u32, point: POINT, effect: *mut u32) -> HRESULT {
    take_drag(this, format!("enter {},{} keys {keys:#x} data {data:p}", point.x, point.y), effect)
}

unsafe extern "system" fn take_drag_leave(this: *mut c_void) -> HRESULT {
    take_drag(this, "leave".to_string(), std::ptr::null_mut())
}

unsafe extern "system" fn take_drag_over(this: *mut c_void, keys: u32, point: POINT, effect: *mut u32) -> HRESULT {
    take_drag(this, format!("over {},{} keys {keys:#x}", point.x, point.y), effect)
}

unsafe extern "system" fn take_drop(this: *mut c_void, data: *mut c_void, keys: u32, point: POINT, effect: *mut u32) -> HRESULT {
    take_drag(this, format!("drop {},{} keys {keys:#x} data {data:p}", point.x, point.y), effect)
}

unsafe extern "system" fn say_cursor_id(this: *mut c_void, id: *mut u32) -> HRESULT {
    if id.is_null() {
        return E_POINTER;
    }
    // SAFETY: as in `query_composition`.
    let seen = &unsafe { &*this.cast::<Composition>() }.seen;
    if seen.cursor_unreadable.load(Ordering::Relaxed) {
        return E_FAIL;
    }
    // SAFETY: `id` is the caller's, and is not null.
    unsafe { *id = seen.cursor.load(Ordering::Relaxed) };
    S_OK
}

unsafe extern "system" fn take_listener(this: *mut c_void, handler: *mut c_void, token: *mut i64) -> HRESULT {
    if handler.is_null() || token.is_null() {
        return E_POINTER;
    }
    // SAFETY: as in `query_composition`.
    let seen = &unsafe { &*this.cast::<Composition>() }.seen;
    if seen.listening_refused.load(Ordering::Relaxed) {
        return E_FAIL;
    }
    // SAFETY: the handler is the caller's live object; borrowing it from its pointer takes no reference, and the clone is this stand-in's own (as the system takes its own reference to what it is given).
    let Some(handler) = (unsafe { ICoreWebView2CursorChangedEventHandler::from_raw_borrowed(&handler) }).cloned() else {
        return E_POINTER;
    };
    *seen.listener.borrow_mut() = Some((FIRST_REGISTRATION, handler));
    // SAFETY: `token` is the caller's, and is not null.
    unsafe { *token = FIRST_REGISTRATION };
    S_OK
}

unsafe extern "system" fn take_back_listener(this: *mut c_void, token: i64) -> HRESULT {
    // SAFETY: as in `query_composition`.
    let seen = &unsafe { &*this.cast::<Composition>() }.seen;
    if let Ok(mut taken) = seen.taken_back.lock() {
        taken.push(token);
    }
    let mut listener = seen.listener.borrow_mut();
    if listener.as_ref().is_some_and(|(held, _)| *held == token) {
        *listener = None;
        S_OK
    } else {
        E_INVALIDARG
    }
}

/// What a page's controller (the stand-in made by `controller`) was told: shared by the object and the test that made it.
#[derive(Default)]
pub(super) struct Keyed {
    /// The handler that `add_AcceleratorKeyPressed` was given, with the registration that it answered, until `remove_AcceleratorKeyPressed` takes that back.
    pub listener: RefCell<Option<(i64, ICoreWebView2AcceleratorKeyPressedEventHandler)>>,
    /// Set to have `add_AcceleratorKeyPressed` refused.
    pub listening_refused: AtomicBool,
    /// Each registration that `remove_AcceleratorKeyPressed` was told to take back, in order (a number that was not given out is refused).
    pub taken_back: Mutex<Vec<i64>>,
    /// Each `SetBounds` that it took, in order: the rectangle's left, top, right and bottom.
    pub bounds: Mutex<Vec<(i32, i32, i32, i32)>>,
    /// Set to have `SetBounds` refused, as a controller that is closing does.
    pub bounds_refused: AtomicBool,
    /// How many times `NotifyParentWindowPositionChanged` was called.
    pub notified: AtomicU32,
    /// Set to have `NotifyParentWindowPositionChanged` refused.
    pub notice_refused: AtomicBool,
}

impl Keyed {
    /// The rectangles that `SetBounds` was given so far, in order.
    pub(super) fn stood_at(&self) -> Vec<(i32, i32, i32, i32)> {
        self.bounds.lock().map(|taken| taken.clone()).unwrap_or_default()
    }

    /// A key is raised, as the system does before the page has it: the handler that is registered is called with the controller as its sender. Whether there was a handler to call (an event that nobody listens to is
    /// raised to nobody), and what it answered the system.
    pub(super) fn raise(&self, controller: &ICoreWebView2Controller, arguments: &ICoreWebView2AcceleratorKeyPressedEventArgs) -> Option<windows::core::Result<()>> {
        // The handler is cloned out, so that nothing of the stand-in is borrowed while the handler runs.
        let handler = self.listener.borrow().as_ref().map(|(_, handler)| handler.clone())?;
        // SAFETY: the handler, the controller and the arguments are live objects; this is the call that the system makes for each key of the page.
        Some(unsafe { handler.Invoke(controller, arguments) })
    }
}

/// What the controller's table points at: the count of the references to it and what it was told.
#[repr(C)]
struct Controller {
    /// Read by COM, never by this file.
    _vtable: &'static ICoreWebView2Controller_Vtbl,
    count: AtomicU32,
    seen: Rc<Keyed>,
}

static CONTROLLER: ICoreWebView2Controller_Vtbl = ICoreWebView2Controller_Vtbl {
    base__: IUnknown_Vtbl { QueryInterface: query_controller, AddRef: add_ref_controller, Release: release_controller },
    IsVisible: no_flag_out,
    SetIsVisible: no_flag,
    Bounds: no_bounds_out,
    SetBounds: take_bounds,
    ZoomFactor: no_number_out,
    SetZoomFactor: no_number,
    add_ZoomFactorChanged: listen,
    remove_ZoomFactorChanged: stop_listening,
    SetBoundsAndZoomFactor: no_bounds_and_zoom,
    MoveFocus: no_move,
    add_MoveFocusRequested: listen,
    remove_MoveFocusRequested: stop_listening,
    add_GotFocus: listen,
    remove_GotFocus: stop_listening,
    add_LostFocus: listen,
    remove_LostFocus: stop_listening,
    add_AcceleratorKeyPressed: take_keys_listener,
    remove_AcceleratorKeyPressed: take_back_keys_listener,
    ParentWindow: no_window_out,
    SetParentWindow: no_window,
    NotifyParentWindowPositionChanged: take_notice,
    Close: no_call,
    CoreWebView2: no_view,
};

/// A page's controller that keeps the handler of the keys that it is given, and writes what it was told in the `Keyed` that comes with it; it answers nothing else.
pub(super) fn controller() -> (ICoreWebView2Controller, Rc<Keyed>) {
    let seen = Rc::new(Keyed::default());
    let object = Box::new(Controller { _vtable: &CONTROLLER, count: AtomicU32::new(1), seen: seen.clone() });
    // SAFETY: the block starts with the pointer to the table of the interface, as a COM object does, and it is given with the one reference that `count` says it has; `release_controller` frees it at the end of its last.
    (unsafe { ICoreWebView2Controller::from_raw(Box::into_raw(object).cast()) }, seen)
}

unsafe extern "system" fn query_controller(this: *mut c_void, iid: *const GUID, object: *mut *mut c_void) -> HRESULT {
    if iid.is_null() || object.is_null() {
        return E_POINTER;
    }
    // SAFETY: both pointers are the caller's, and neither is null.
    let (iid, object) = unsafe { (&*iid, &mut *object) };
    if *iid == IUnknown::IID || *iid == ICoreWebView2Controller::IID {
        // SAFETY: `this` is the block that `controller` made, which is there while a reference to it is.
        unsafe { add_ref_controller(this) };
        *object = this;
        S_OK
    } else {
        *object = std::ptr::null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn add_ref_controller(this: *mut c_void) -> u32 {
    // SAFETY: as in `query_controller`.
    unsafe { &*this.cast::<Controller>() }.count.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn release_controller(this: *mut c_void) -> u32 {
    // SAFETY: as in `query_controller`.
    let left = unsafe { &*this.cast::<Controller>() }.count.fetch_sub(1, Ordering::AcqRel) - 1;
    if left == 0 {
        // SAFETY: that was the last reference, so nothing else reads the block, which `controller` made with a `Box`.
        drop(unsafe { Box::from_raw(this.cast::<Controller>()) });
    }
    left
}

unsafe extern "system" fn no_flag_out(_this: *mut c_void, _flag: *mut BOOL) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_flag(_this: *mut c_void, _flag: BOOL) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_bounds_out(_this: *mut c_void, _bounds: *mut RECT) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn take_bounds(this: *mut c_void, bounds: RECT) -> HRESULT {
    // SAFETY: as in `query_controller`.
    let seen = &unsafe { &*this.cast::<Controller>() }.seen;
    if let Ok(mut taken) = seen.bounds.lock() {
        taken.push((bounds.left, bounds.top, bounds.right, bounds.bottom));
    }
    if seen.bounds_refused.load(Ordering::Relaxed) { E_FAIL } else { S_OK }
}

unsafe extern "system" fn take_notice(this: *mut c_void) -> HRESULT {
    // SAFETY: as in `query_controller`.
    let seen = &unsafe { &*this.cast::<Controller>() }.seen;
    seen.notified.fetch_add(1, Ordering::Relaxed);
    if seen.notice_refused.load(Ordering::Relaxed) { E_FAIL } else { S_OK }
}

unsafe extern "system" fn no_number_out(_this: *mut c_void, _number: *mut f64) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_number(_this: *mut c_void, _number: f64) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_bounds_and_zoom(_this: *mut c_void, _bounds: RECT, _zoom: f64) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_move(_this: *mut c_void, _reason: COREWEBVIEW2_MOVE_FOCUS_REASON) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_window_out(_this: *mut c_void, _window: *mut HWND) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_window(_this: *mut c_void, _window: HWND) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_call(_this: *mut c_void) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_view(_this: *mut c_void, _view: *mut *mut c_void) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn take_keys_listener(this: *mut c_void, handler: *mut c_void, token: *mut i64) -> HRESULT {
    if handler.is_null() || token.is_null() {
        return E_POINTER;
    }
    // SAFETY: as in `query_controller`.
    let seen = &unsafe { &*this.cast::<Controller>() }.seen;
    if seen.listening_refused.load(Ordering::Relaxed) {
        return E_FAIL;
    }
    // SAFETY: the handler is the caller's live object; borrowing it from its pointer takes no reference, and the clone is this stand-in's own (as the system takes its own reference to what it is given).
    let Some(handler) = (unsafe { ICoreWebView2AcceleratorKeyPressedEventHandler::from_raw_borrowed(&handler) }).cloned() else {
        return E_POINTER;
    };
    *seen.listener.borrow_mut() = Some((FIRST_REGISTRATION, handler));
    // SAFETY: `token` is the caller's, and is not null.
    unsafe { *token = FIRST_REGISTRATION };
    S_OK
}

unsafe extern "system" fn take_back_keys_listener(this: *mut c_void, token: i64) -> HRESULT {
    // SAFETY: as in `query_controller`.
    let seen = &unsafe { &*this.cast::<Controller>() }.seen;
    if let Ok(mut taken) = seen.taken_back.lock() {
        taken.push(token);
    }
    let mut listener = seen.listener.borrow_mut();
    if listener.as_ref().is_some_and(|(held, _)| *held == token) {
        *listener = None;
        S_OK
    } else {
        E_INVALIDARG
    }
}

/// What the arguments of one key (the stand-in made by `key_args`) say, and what was done with them: the first fields are what the system says of the key, set by the test that makes them, and the last two are written by the
/// handler's calls.
#[derive(Default)]
pub(super) struct Pressed {
    /// The kind of event (`COREWEBVIEW2_KEY_EVENT_KIND`: 0 down, 1 up, 2 system key down, 3 system key up).
    pub kind: i32,
    pub vkey: u32,
    pub scan: u32,
    pub extended: bool,
    /// The system's word that the Alt key is down for this event.
    pub menu: bool,
    /// The key was down already: a repeat.
    pub was_down: bool,
    /// Set to have `VirtualKey` answer a failure instead of the number.
    pub unreadable: bool,
    /// Set to have `SetHandled` refused.
    pub refuses: bool,
    /// What `SetHandled` was last told: whether the key is kept from the page.
    pub handled: Cell<bool>,
    /// How many times `SetHandled` was called.
    pub marked: Cell<u32>,
}

/// What the key arguments' table points at: the count of the references to it and what it says of the key.
#[repr(C)]
struct Arguments {
    /// Read by COM, never by this file.
    _vtable: &'static ICoreWebView2AcceleratorKeyPressedEventArgs_Vtbl,
    count: AtomicU32,
    seen: Rc<Pressed>,
}

static ARGUMENTS: ICoreWebView2AcceleratorKeyPressedEventArgs_Vtbl = ICoreWebView2AcceleratorKeyPressedEventArgs_Vtbl {
    base__: IUnknown_Vtbl { QueryInterface: query_arguments, AddRef: add_ref_arguments, Release: release_arguments },
    KeyEventKind: say_kind,
    VirtualKey: say_virtual_key,
    KeyEventLParam: no_lparam,
    PhysicalKeyStatus: say_status,
    Handled: say_handled,
    SetHandled: take_handled,
};

/// The arguments of a key that say what `seen` says, and write what the handler does with them in it.
pub(super) fn key_args(seen: &Rc<Pressed>) -> ICoreWebView2AcceleratorKeyPressedEventArgs {
    let object = Box::new(Arguments { _vtable: &ARGUMENTS, count: AtomicU32::new(1), seen: seen.clone() });
    // SAFETY: the block starts with the pointer to the table of the interface, as a COM object does, and it is given with the one reference that `count` says it has; `release_arguments` frees it at the end of its last.
    unsafe { ICoreWebView2AcceleratorKeyPressedEventArgs::from_raw(Box::into_raw(object).cast()) }
}

unsafe extern "system" fn query_arguments(this: *mut c_void, iid: *const GUID, object: *mut *mut c_void) -> HRESULT {
    if iid.is_null() || object.is_null() {
        return E_POINTER;
    }
    // SAFETY: both pointers are the caller's, and neither is null.
    let (iid, object) = unsafe { (&*iid, &mut *object) };
    if *iid == IUnknown::IID || *iid == ICoreWebView2AcceleratorKeyPressedEventArgs::IID {
        // SAFETY: `this` is the block that `key_args` made, which is there while a reference to it is.
        unsafe { add_ref_arguments(this) };
        *object = this;
        S_OK
    } else {
        *object = std::ptr::null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn add_ref_arguments(this: *mut c_void) -> u32 {
    // SAFETY: as in `query_arguments`.
    unsafe { &*this.cast::<Arguments>() }.count.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn release_arguments(this: *mut c_void) -> u32 {
    // SAFETY: as in `query_arguments`.
    let left = unsafe { &*this.cast::<Arguments>() }.count.fetch_sub(1, Ordering::AcqRel) - 1;
    if left == 0 {
        // SAFETY: that was the last reference, so nothing else reads the block, which `key_args` made with a `Box`.
        drop(unsafe { Box::from_raw(this.cast::<Arguments>()) });
    }
    left
}

unsafe extern "system" fn say_kind(this: *mut c_void, kind: *mut COREWEBVIEW2_KEY_EVENT_KIND) -> HRESULT {
    if kind.is_null() {
        return E_POINTER;
    }
    // SAFETY: as in `query_arguments`.
    let seen = &unsafe { &*this.cast::<Arguments>() }.seen;
    // SAFETY: `kind` is the caller's and is not null.
    unsafe { *kind = COREWEBVIEW2_KEY_EVENT_KIND(seen.kind) };
    S_OK
}

unsafe extern "system" fn say_virtual_key(this: *mut c_void, vkey: *mut u32) -> HRESULT {
    if vkey.is_null() {
        return E_POINTER;
    }
    // SAFETY: as in `query_arguments`.
    let seen = &unsafe { &*this.cast::<Arguments>() }.seen;
    if seen.unreadable {
        return E_FAIL;
    }
    // SAFETY: `vkey` is the caller's and is not null.
    unsafe { *vkey = seen.vkey };
    S_OK
}

unsafe extern "system" fn no_lparam(_this: *mut c_void, _lparam: *mut i32) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn say_status(this: *mut c_void, status: *mut COREWEBVIEW2_PHYSICAL_KEY_STATUS) -> HRESULT {
    if status.is_null() {
        return E_POINTER;
    }
    // SAFETY: as in `query_arguments`.
    let seen = &unsafe { &*this.cast::<Arguments>() }.seen;
    let released = seen.kind == 1 || seen.kind == 3;
    // SAFETY: `status` is the caller's and is not null.
    unsafe {
        *status = COREWEBVIEW2_PHYSICAL_KEY_STATUS {
            RepeatCount: 1,
            ScanCode: seen.scan,
            IsExtendedKey: seen.extended.into(),
            IsMenuKeyDown: seen.menu.into(),
            WasKeyDown: (seen.was_down || released).into(),
            IsKeyReleased: released.into(),
        };
    }
    S_OK
}

unsafe extern "system" fn say_handled(this: *mut c_void, handled: *mut BOOL) -> HRESULT {
    if handled.is_null() {
        return E_POINTER;
    }
    // SAFETY: as in `query_arguments`.
    let seen = &unsafe { &*this.cast::<Arguments>() }.seen;
    // SAFETY: `handled` is the caller's and is not null.
    unsafe { *handled = seen.handled.get().into() };
    S_OK
}

unsafe extern "system" fn take_handled(this: *mut c_void, handled: BOOL) -> HRESULT {
    // SAFETY: as in `query_arguments`.
    let seen = &unsafe { &*this.cast::<Arguments>() }.seen;
    seen.marked.set(seen.marked.get() + 1);
    if seen.refuses {
        return E_FAIL;
    }
    seen.handled.set(handled.as_bool());
    S_OK
}

/// What the data of a drag is, for the tests: the source's own object, which the page reads from and the host only holds between the steps of a drag and hands on. The stand-in answers for its interface only and
/// has nothing to give; it is freed with its last reference, and the flag that comes with it says so.
#[repr(C)]
struct Data {
    /// Read by COM, never by this file.
    _vtable: &'static IDataObject_Vtbl,
    count: AtomicU32,
    released: Arc<AtomicBool>,
}

static DATA: IDataObject_Vtbl = IDataObject_Vtbl {
    base__: IUnknown_Vtbl { QueryInterface: query_data, AddRef: add_ref_data, Release: release_data },
    GetData: no_data,
    GetDataHere: no_data,
    QueryGetData: no_format,
    GetCanonicalFormatEtc: no_canonical,
    SetData: no_set,
    EnumFormatEtc: no_formats,
    DAdvise: no_advise,
    DUnadvise: no_unadvise,
    EnumDAdvise: no_advisers,
};

/// A data object that holds nothing, and the flag that is set when the last reference to it is let go of.
pub(super) fn data_object() -> (IDataObject, Arc<AtomicBool>) {
    let released = Arc::new(AtomicBool::new(false));
    let object = Box::new(Data { _vtable: &DATA, count: AtomicU32::new(1), released: released.clone() });
    // SAFETY: the block starts with the pointer to the table of the interface, as a COM object does, and it is given with the one reference that `count` says it has; `release_data` frees it at the end of its last.
    (unsafe { IDataObject::from_raw(Box::into_raw(object).cast()) }, released)
}

unsafe extern "system" fn query_data(this: *mut c_void, iid: *const GUID, object: *mut *mut c_void) -> HRESULT {
    if iid.is_null() || object.is_null() {
        return E_POINTER;
    }
    // SAFETY: both pointers are the caller's, and neither is null.
    let (iid, object) = unsafe { (&*iid, &mut *object) };
    if *iid == IUnknown::IID || *iid == IDataObject::IID {
        // SAFETY: `this` is the block that `data_object` made, which is there while a reference to it is.
        unsafe { add_ref_data(this) };
        *object = this;
        S_OK
    } else {
        *object = std::ptr::null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn add_ref_data(this: *mut c_void) -> u32 {
    // SAFETY: as in `query_data`.
    unsafe { &*this.cast::<Data>() }.count.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn release_data(this: *mut c_void) -> u32 {
    // SAFETY: as in `query_data`.
    let left = unsafe { &*this.cast::<Data>() }.count.fetch_sub(1, Ordering::AcqRel) - 1;
    if left == 0 {
        // SAFETY: that was the last reference, so nothing else reads the block, which `data_object` made with a `Box`.
        let gone = unsafe { Box::from_raw(this.cast::<Data>()) };
        gone.released.store(true, Ordering::Release);
    }
    left
}

unsafe extern "system" fn no_data(_this: *mut c_void, _format: *const FORMATETC, _medium: *mut STGMEDIUM) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_format(_this: *mut c_void, _format: *const FORMATETC) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_canonical(_this: *mut c_void, _format: *const FORMATETC, _out: *mut FORMATETC) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_set(_this: *mut c_void, _format: *const FORMATETC, _medium: *const STGMEDIUM, _release: BOOL) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_formats(_this: *mut c_void, _direction: u32, _formats: *mut *mut c_void) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_advise(_this: *mut c_void, _format: *const FORMATETC, _flags: u32, _sink: *mut c_void, _connection: *mut u32) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_unadvise(_this: *mut c_void, _connection: u32) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn no_advisers(_this: *mut c_void, _advisers: *mut *mut c_void) -> HRESULT {
    E_NOTIMPL
}

/// What a drop target (the stand-in for the window's own: GPUI Fast's, the one that the system calls for a drag over the window) was told, in order, as words, and what it answers.
#[derive(Default)]
pub(super) struct Targeted {
    /// Each step it took: `enter 425,350 keys 0x1 data <the object's address> allowed 0x7`, `over ...`, `leave`, `drop ...`.
    pub calls: RefCell<Vec<String>>,
    /// The effect that `DragEnter`, `DragOver` and `Drop` write to their effect.
    pub effect: Cell<u32>,
}

/// What the drop target's table points at: the count of the references to it and what it was told.
#[repr(C)]
struct Target {
    /// Read by COM, never by this file.
    _vtable: &'static IDropTarget_Vtbl,
    count: AtomicU32,
    seen: Rc<Targeted>,
}

static TARGET: IDropTarget_Vtbl = IDropTarget_Vtbl {
    base__: IUnknown_Vtbl { QueryInterface: query_target, AddRef: add_ref_target, Release: release_target },
    DragEnter: target_enter,
    DragOver: target_over,
    DragLeave: target_leave,
    Drop: target_drop,
};

/// A drop target that writes the steps of a drag in the `Targeted` that comes with it, and answers each with the effect that it is told.
pub(super) fn drop_target() -> (IDropTarget, Rc<Targeted>) {
    let seen = Rc::new(Targeted::default());
    let object = Box::new(Target { _vtable: &TARGET, count: AtomicU32::new(1), seen: seen.clone() });
    // SAFETY: as in `data_object`; `release_target` frees the block at the end of its last reference.
    (unsafe { IDropTarget::from_raw(Box::into_raw(object).cast()) }, seen)
}

unsafe extern "system" fn query_target(this: *mut c_void, iid: *const GUID, object: *mut *mut c_void) -> HRESULT {
    if iid.is_null() || object.is_null() {
        return E_POINTER;
    }
    // SAFETY: both pointers are the caller's, and neither is null.
    let (iid, object) = unsafe { (&*iid, &mut *object) };
    if *iid == IUnknown::IID || *iid == IDropTarget::IID {
        // SAFETY: `this` is the block that `drop_target` made, which is there while a reference to it is.
        unsafe { add_ref_target(this) };
        *object = this;
        S_OK
    } else {
        *object = std::ptr::null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn add_ref_target(this: *mut c_void) -> u32 {
    // SAFETY: as in `query_target`.
    unsafe { &*this.cast::<Target>() }.count.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn release_target(this: *mut c_void) -> u32 {
    // SAFETY: as in `query_target`.
    let left = unsafe { &*this.cast::<Target>() }.count.fetch_sub(1, Ordering::AcqRel) - 1;
    if left == 0 {
        // SAFETY: that was the last reference, so nothing else reads the block, which `drop_target` made with a `Box`.
        drop(unsafe { Box::from_raw(this.cast::<Target>()) });
    }
    left
}

/// Writes a step in the record and says the effect that the target answers with, to `effect` where there is one.
fn target_step(this: *mut c_void, step: String, effect: *mut DROPEFFECT) -> HRESULT {
    // SAFETY: as in `query_target`.
    let seen = &unsafe { &*this.cast::<Target>() }.seen;
    // SAFETY: `effect` is the caller's, and is read only where it is not null.
    let allowed = if effect.is_null() { String::new() } else { format!(" allowed {:#x}", unsafe { (*effect).0 }) };
    seen.calls.borrow_mut().push(format!("{step}{allowed}"));
    if !effect.is_null() {
        // SAFETY: as above.
        unsafe { *effect = DROPEFFECT(seen.effect.get()) };
    }
    S_OK
}

unsafe extern "system" fn target_enter(this: *mut c_void, data: *mut c_void, keys: MODIFIERKEYS_FLAGS, at: POINTL, effect: *mut DROPEFFECT) -> HRESULT {
    target_step(this, format!("enter {},{} keys {:#x} data {data:p}", at.x, at.y, keys.0), effect)
}

unsafe extern "system" fn target_over(this: *mut c_void, keys: MODIFIERKEYS_FLAGS, at: POINTL, effect: *mut DROPEFFECT) -> HRESULT {
    target_step(this, format!("over {},{} keys {:#x}", at.x, at.y, keys.0), effect)
}

unsafe extern "system" fn target_leave(this: *mut c_void) -> HRESULT {
    target_step(this, "leave".to_string(), std::ptr::null_mut())
}

unsafe extern "system" fn target_drop(this: *mut c_void, data: *mut c_void, keys: MODIFIERKEYS_FLAGS, at: POINTL, effect: *mut DROPEFFECT) -> HRESULT {
    target_step(this, format!("drop {},{} keys {:#x} data {data:p}", at.x, at.y, keys.0), effect)
}

/// An object that is made by hand, whatever its interface: the pointer to the table of the interface's functions (read by COM, never by this file), the count of the references to it, and what it keeps.
#[repr(C)]
struct Made<D> {
    _vtable: *const c_void,
    count: AtomicU32,
    kept: D,
}

/// The object that keeps `kept`, as the interface `I` whose table `vtable` points at, given with the one reference that `count` says it has: `release_of` frees it at the end of its last.
fn make<I: Interface, D>(vtable: *const c_void, kept: D) -> I {
    let object = Box::new(Made { _vtable: vtable, count: AtomicU32::new(1), kept });
    // SAFETY: the block starts with the pointer to the table of the interface, as a COM object does, and it is given with the one reference that `count` says it has.
    unsafe { I::from_raw(Box::into_raw(object).cast()) }
}

/// What the object `this` keeps.
///
/// # Safety
/// `this` is the block that `make` made with a `D`, which is there while a reference to it is, and what is given back is not kept past that.
unsafe fn kept_by<'a, D>(this: *mut c_void) -> &'a D {
    // SAFETY: as the contract says.
    &unsafe { &*this.cast::<Made<D>>() }.kept
}

unsafe extern "system" fn query_of<I: Interface, D>(this: *mut c_void, iid: *const GUID, object: *mut *mut c_void) -> HRESULT {
    if iid.is_null() || object.is_null() {
        return E_POINTER;
    }
    // SAFETY: both pointers are the caller's, and neither is null.
    let (iid, object) = unsafe { (&*iid, &mut *object) };
    if *iid == IUnknown::IID || *iid == I::IID {
        // SAFETY: `this` is the block that `make` made, which is there while a reference to it is.
        unsafe { add_ref_of::<D>(this) };
        *object = this;
        S_OK
    } else {
        *object = std::ptr::null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn add_ref_of<D>(this: *mut c_void) -> u32 {
    // SAFETY: as in `query_of`.
    unsafe { &*this.cast::<Made<D>>() }.count.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn release_of<D>(this: *mut c_void) -> u32 {
    // SAFETY: as in `query_of`.
    let left = unsafe { &*this.cast::<Made<D>>() }.count.fetch_sub(1, Ordering::AcqRel) - 1;
    if left == 0 {
        // SAFETY: that was the last reference, so nothing else reads the block, which `make` made with a `Box`.
        drop(unsafe { Box::from_raw(this.cast::<Made<D>>()) });
    }
    left
}

/// What a page's web view (the stand-in made by `devtools`) was asked of the protocol and how it is told to answer: shared by the object and the test that made it.
#[derive(Default)]
pub(super) struct Traced {
    /// Each `CallDevToolsProtocolMethod` that it took, in order: the method, the parameters (JSON), and the handler that is to be told how the call ended (held as the system holds it, by a reference of its own).
    pub calls: RefCell<Vec<(String, String, ICoreWebView2CallDevToolsProtocolMethodCompletedHandler)>>,
    /// The name of each event that a receiver was asked for, in order.
    pub receivers: RefCell<Vec<String>>,
    /// The handlers that were added to a receiver, each with the registration that it was given, until `remove_DevToolsProtocolEventReceived` takes that back.
    pub added: RefCell<Vec<(i64, ICoreWebView2DevToolsProtocolEventReceivedEventHandler)>>,
    /// How many registrations were given out: the next one is `FIRST_REGISTRATION` and this many more.
    given: Cell<i64>,
    /// Each registration that a receiver was told to take back, in order (a number that was not given out is refused).
    pub taken_back: RefCell<Vec<i64>>,
    /// Set to have `CallDevToolsProtocolMethod` refused at once, as a web view that is closing does.
    pub refuses_calls: Cell<bool>,
    /// Set to have `GetDevToolsProtocolEventReceiver` refused.
    pub refuses_receivers: Cell<bool>,
    /// Set to have `add_DevToolsProtocolEventReceived` refused.
    pub refuses_handlers: Cell<bool>,
    /// Each script that `AddScriptToExecuteOnDocumentCreated` took, in order: its source, and the handler that is to be told the id that it was given (held as the system holds it, by a reference of its own).
    pub scripts: RefCell<Vec<(String, ICoreWebView2AddScriptToExecuteOnDocumentCreatedCompletedHandler)>>,
    /// Each id that `RemoveScriptToExecuteOnDocumentCreated` was told to take away, in order.
    pub scripts_taken_away: RefCell<Vec<String>>,
    /// Each source that `ExecuteScript` took, in order, with the handler that is to be told how it ended.
    pub runs: RefCell<Vec<(String, ICoreWebView2ExecuteScriptCompletedHandler)>>,
    /// The handlers that were added for the messages of the page (`add_WebMessageReceived`), each with the registration that it was given, until `remove_WebMessageReceived` takes that back.
    pub hearing: RefCell<Vec<(i64, ICoreWebView2WebMessageReceivedEventHandler)>>,
    /// Each registration of that kind that was taken back, in order (a number that was not given out is refused).
    pub hearing_taken_back: RefCell<Vec<i64>>,
    /// Set to have `AddScriptToExecuteOnDocumentCreated` refused at once.
    pub refuses_scripts: Cell<bool>,
    /// Set to have `ExecuteScript` refused at once.
    pub refuses_runs: Cell<bool>,
    /// Set to have `add_WebMessageReceived` refused.
    pub refuses_hearing: Cell<bool>,
}

/// A web view that takes the calls of the protocol and the requests for a receiver of its events, keeps what it was asked, and writes all of it in the `Traced` that comes with it; it answers nothing else.
pub(super) fn devtools() -> (ICoreWebView2, Rc<Traced>) {
    let seen = Rc::new(Traced::default());
    (make(std::ptr::from_ref(view_table()).cast(), seen.clone()), seen)
}

/// The arguments of an event of the protocol, as the system raises it to a handler: they say the parameters `json` and nothing else.
pub(super) fn event_arguments(json: &str) -> ICoreWebView2DevToolsProtocolEventReceivedEventArgs {
    make(std::ptr::from_ref(&PROTOCOL_ARGUMENTS).cast(), json.to_string())
}

/// The arguments of a message that a page posted to the window, as the system raises it to a handler: with `Some(text)` the page posted a string and `TryGetWebMessageAsString` says it; with `None` it posted
/// anything else (a value that is no string), and that call fails, as the system's does. The source and the JSON form of the message are not done.
pub(super) fn message_arguments(text: Option<&str>) -> ICoreWebView2WebMessageReceivedEventArgs {
    make(std::ptr::from_ref(&MESSAGE_ARGUMENTS).cast(), text.map(str::to_string))
}

/// What every function of the web view's table is but the few that the pick and the record call: it says that it is not done.
unsafe extern "system" fn not_done() -> HRESULT {
    E_NOTIMPL
}

/// The table of the web view's functions. It has fifty-eight of its own besides the three of COM, and the pick and the record call seven of them, so all are written at once, being of a size, with the function that says
/// it is not done, and those that are done are put in their places.
fn view_table() -> &'static ICoreWebView2_Vtbl {
    static TABLE: OnceLock<&'static ICoreWebView2_Vtbl> = OnceLock::new();
    TABLE.get_or_init(|| {
        type Slot = unsafe extern "system" fn() -> HRESULT;
        let mut table = MaybeUninit::<ICoreWebView2_Vtbl>::uninit();
        for at in 0..std::mem::size_of::<ICoreWebView2_Vtbl>() / std::mem::size_of::<Slot>() {
            // SAFETY: the table is a block of nothing but functions, each as big as a `Slot`; this writes each, inside the block, before the table is read as one.
            unsafe { table.as_mut_ptr().cast::<Slot>().add(at).write(not_done) };
        }
        // SAFETY: every slot of it was written, with a function.
        let mut table = unsafe { table.assume_init() };
        table.base__ = IUnknown_Vtbl { QueryInterface: query_of::<ICoreWebView2, Rc<Traced>>, AddRef: add_ref_of::<Rc<Traced>>, Release: release_of::<Rc<Traced>> };
        table.CallDevToolsProtocolMethod = take_a_call;
        table.GetDevToolsProtocolEventReceiver = take_a_receiver;
        table.AddScriptToExecuteOnDocumentCreated = take_a_script;
        table.RemoveScriptToExecuteOnDocumentCreated = take_a_script_away;
        table.ExecuteScript = take_a_run;
        table.add_WebMessageReceived = take_a_listener;
        table.remove_WebMessageReceived = take_a_listener_back;
        Box::leak(Box::new(table))
    })
}

static RECEIVER: ICoreWebView2DevToolsProtocolEventReceiver_Vtbl = ICoreWebView2DevToolsProtocolEventReceiver_Vtbl {
    base__: IUnknown_Vtbl {
        QueryInterface: query_of::<ICoreWebView2DevToolsProtocolEventReceiver, Rc<Traced>>,
        AddRef: add_ref_of::<Rc<Traced>>,
        Release: release_of::<Rc<Traced>>,
    },
    add_DevToolsProtocolEventReceived: take_a_handler,
    remove_DevToolsProtocolEventReceived: take_a_handler_back,
};

static PROTOCOL_ARGUMENTS: ICoreWebView2DevToolsProtocolEventReceivedEventArgs_Vtbl = ICoreWebView2DevToolsProtocolEventReceivedEventArgs_Vtbl {
    base__: IUnknown_Vtbl {
        QueryInterface: query_of::<ICoreWebView2DevToolsProtocolEventReceivedEventArgs, String>,
        AddRef: add_ref_of::<String>,
        Release: release_of::<String>,
    },
    ParameterObjectAsJson: say_parameters,
};

unsafe extern "system" fn take_a_call(this: *mut c_void, method: PCWSTR, parameters: PCWSTR, handler: *mut c_void) -> HRESULT {
    // SAFETY: `this` is the block that `devtools` made, which is there while a reference to it is.
    let seen = unsafe { kept_by::<Rc<Traced>>(this) };
    if seen.refuses_calls.get() {
        return E_FAIL;
    }
    // SAFETY: the handler is the caller's live object; borrowing it from its pointer takes no reference, and the clone is this stand-in's own (as the system takes its own reference to what it is given).
    let Some(handler) = (unsafe { ICoreWebView2CallDevToolsProtocolMethodCompletedHandler::from_raw_borrowed(&handler) }).cloned() else {
        return E_POINTER;
    };
    // SAFETY: both texts are the caller's, and NUL-ended.
    let (method, parameters) = unsafe { (method.to_string().unwrap_or_default(), parameters.to_string().unwrap_or_default()) };
    seen.calls.borrow_mut().push((method, parameters, handler));
    S_OK
}

unsafe extern "system" fn take_a_receiver(this: *mut c_void, event: PCWSTR, receiver: *mut *mut c_void) -> HRESULT {
    if receiver.is_null() {
        return E_POINTER;
    }
    // SAFETY: as in `take_a_call`.
    let seen = unsafe { kept_by::<Rc<Traced>>(this) };
    if seen.refuses_receivers.get() {
        return E_FAIL;
    }
    // SAFETY: the text is the caller's, and NUL-ended.
    seen.receivers.borrow_mut().push(unsafe { event.to_string() }.unwrap_or_default());
    let object: ICoreWebView2DevToolsProtocolEventReceiver = make(std::ptr::from_ref(&RECEIVER).cast(), seen.clone());
    // SAFETY: `receiver` is the caller's, and is not null; the one reference that the object has is the caller's from here.
    unsafe { *receiver = object.into_raw() };
    S_OK
}

unsafe extern "system" fn take_a_handler(this: *mut c_void, handler: *mut c_void, token: *mut i64) -> HRESULT {
    if handler.is_null() || token.is_null() {
        return E_POINTER;
    }
    // SAFETY: as in `take_a_call`; here the block is the receiver's, which keeps the same.
    let seen = unsafe { kept_by::<Rc<Traced>>(this) };
    if seen.refuses_handlers.get() {
        return E_FAIL;
    }
    // SAFETY: as in `take_a_call`: the handler is the caller's live object, and the clone is this stand-in's own.
    let Some(handler) = (unsafe { ICoreWebView2DevToolsProtocolEventReceivedEventHandler::from_raw_borrowed(&handler) }).cloned() else {
        return E_POINTER;
    };
    let registration = FIRST_REGISTRATION + seen.given.get();
    seen.given.set(seen.given.get() + 1);
    seen.added.borrow_mut().push((registration, handler));
    // SAFETY: `token` is the caller's, and is not null.
    unsafe { *token = registration };
    S_OK
}

unsafe extern "system" fn take_a_handler_back(this: *mut c_void, token: i64) -> HRESULT {
    // SAFETY: as in `take_a_handler`.
    let seen = unsafe { kept_by::<Rc<Traced>>(this) };
    seen.taken_back.borrow_mut().push(token);
    let mut added = seen.added.borrow_mut();
    match added.iter().position(|(held, _)| *held == token) {
        Some(at) => {
            added.remove(at);
            S_OK
        }
        None => E_INVALIDARG,
    }
}

unsafe extern "system" fn say_parameters(this: *mut c_void, value: *mut PWSTR) -> HRESULT {
    if value.is_null() {
        return E_POINTER;
    }
    // SAFETY: `this` is the block that `event_arguments` made, which keeps the text; `value` is the caller's and is not null. The text is allocated as the runtime allocates its own, for the caller to free.
    unsafe { *value = webview2_com::pwstr_from_str(kept_by::<String>(this)) };
    S_OK
}

static MESSAGE_ARGUMENTS: ICoreWebView2WebMessageReceivedEventArgs_Vtbl = ICoreWebView2WebMessageReceivedEventArgs_Vtbl {
    base__: IUnknown_Vtbl {
        QueryInterface: query_of::<ICoreWebView2WebMessageReceivedEventArgs, Option<String>>,
        AddRef: add_ref_of::<Option<String>>,
        Release: release_of::<Option<String>>,
    },
    Source: message_not_done,
    WebMessageAsJson: message_not_done,
    TryGetWebMessageAsString: say_message,
};

unsafe extern "system" fn message_not_done(_this: *mut c_void, _value: *mut PWSTR) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn say_message(this: *mut c_void, value: *mut PWSTR) -> HRESULT {
    if value.is_null() {
        return E_POINTER;
    }
    // SAFETY: `this` is the block that `message_arguments` made, which keeps the text if the page posted one.
    let Some(text) = (unsafe { kept_by::<Option<String>>(this) }) else {
        return E_INVALIDARG;
    };
    // SAFETY: `value` is the caller's and is not null. The text is allocated as the runtime allocates its own, for the caller to free.
    unsafe { *value = webview2_com::pwstr_from_str(text) };
    S_OK
}

unsafe extern "system" fn take_a_script(this: *mut c_void, source: PCWSTR, handler: *mut c_void) -> HRESULT {
    // SAFETY: as in `take_a_call`.
    let seen = unsafe { kept_by::<Rc<Traced>>(this) };
    if seen.refuses_scripts.get() {
        return E_FAIL;
    }
    // SAFETY: as in `take_a_call`: the handler is the caller's live object, and the clone is this stand-in's own.
    let Some(handler) = (unsafe { ICoreWebView2AddScriptToExecuteOnDocumentCreatedCompletedHandler::from_raw_borrowed(&handler) }).cloned() else {
        return E_POINTER;
    };
    // SAFETY: the text is the caller's, and NUL-ended.
    let source = unsafe { source.to_string() }.unwrap_or_default();
    seen.scripts.borrow_mut().push((source, handler));
    S_OK
}

unsafe extern "system" fn take_a_script_away(this: *mut c_void, id: PCWSTR) -> HRESULT {
    // SAFETY: as in `take_a_call`.
    let seen = unsafe { kept_by::<Rc<Traced>>(this) };
    // SAFETY: the text is the caller's, and NUL-ended.
    seen.scripts_taken_away.borrow_mut().push(unsafe { id.to_string() }.unwrap_or_default());
    S_OK
}

unsafe extern "system" fn take_a_run(this: *mut c_void, source: PCWSTR, handler: *mut c_void) -> HRESULT {
    // SAFETY: as in `take_a_call`.
    let seen = unsafe { kept_by::<Rc<Traced>>(this) };
    if seen.refuses_runs.get() {
        return E_FAIL;
    }
    // SAFETY: as in `take_a_call`: the handler is the caller's live object, and the clone is this stand-in's own.
    let Some(handler) = (unsafe { ICoreWebView2ExecuteScriptCompletedHandler::from_raw_borrowed(&handler) }).cloned() else {
        return E_POINTER;
    };
    // SAFETY: the text is the caller's, and NUL-ended.
    let source = unsafe { source.to_string() }.unwrap_or_default();
    seen.runs.borrow_mut().push((source, handler));
    S_OK
}

unsafe extern "system" fn take_a_listener(this: *mut c_void, handler: *mut c_void, token: *mut i64) -> HRESULT {
    if handler.is_null() || token.is_null() {
        return E_POINTER;
    }
    // SAFETY: as in `take_a_call`.
    let seen = unsafe { kept_by::<Rc<Traced>>(this) };
    if seen.refuses_hearing.get() {
        return E_FAIL;
    }
    // SAFETY: as in `take_a_call`: the handler is the caller's live object, and the clone is this stand-in's own.
    let Some(handler) = (unsafe { ICoreWebView2WebMessageReceivedEventHandler::from_raw_borrowed(&handler) }).cloned() else {
        return E_POINTER;
    };
    let registration = FIRST_REGISTRATION + seen.given.get();
    seen.given.set(seen.given.get() + 1);
    seen.hearing.borrow_mut().push((registration, handler));
    // SAFETY: `token` is the caller's, and is not null.
    unsafe { *token = registration };
    S_OK
}

unsafe extern "system" fn take_a_listener_back(this: *mut c_void, token: i64) -> HRESULT {
    // SAFETY: as in `take_a_call`.
    let seen = unsafe { kept_by::<Rc<Traced>>(this) };
    seen.hearing_taken_back.borrow_mut().push(token);
    let mut hearing = seen.hearing.borrow_mut();
    match hearing.iter().position(|(held, _)| *held == token) {
        Some(at) => {
            hearing.remove(at);
            S_OK
        }
        None => E_INVALIDARG,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stand_in_says_its_version_answers_for_its_interface_only_and_is_freed_with_its_last_reference() {
        let (environment, released) = environment("157.0.4341.60");
        let mut version = PWSTR::null();
        // SAFETY: the object is live, and `version` is written by the call.
        unsafe { environment.BrowserVersionString(&mut version) }.expect("it says its version");
        assert_eq!(webview2_com::take_pwstr(version), "157.0.4341.60");
        let other = environment.cast::<IUnknown>().expect("it is a COM object");
        assert!(environment.cast::<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment3>().is_err(), "it is no more than what it says");
        drop(environment);
        assert!(!released.load(Ordering::Acquire), "a reference is still held");
        drop(other);
        assert!(released.load(Ordering::Acquire), "the last one was let go of");
    }

    #[test]
    fn the_stand_in_web_view_answers_for_its_interface_only_and_lets_go_of_what_it_writes_to_with_its_last_reference() {
        let (view, seen) = devtools();
        assert_eq!(Rc::strong_count(&seen), 2, "the web view holds what it writes to");
        let other = view.cast::<IUnknown>().expect("it is a COM object");
        assert!(view.cast::<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_2>().is_err(), "it is no more than what it says");
        drop(view);
        assert_eq!(Rc::strong_count(&seen), 2, "a reference is still held");
        drop(other);
        assert_eq!(Rc::strong_count(&seen), 1, "the last one was let go of, and the object with it");
    }
}
