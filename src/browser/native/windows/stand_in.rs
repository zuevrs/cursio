//! Stand-ins for the objects of the web view's runtime, for the tests of this folder. No test starts the runtime (that is a process, and a window run is for a scratch world), and a COM object cannot be
//! made here with `#[implement]` (the macro names the crate `windows_core`, which Cursio does not depend on: the only objects that are made are the handlers of the binding crate), so an object is made by
//! hand: a block of memory whose first word points at the table of the interface's functions, which is all that a COM object is.

use super::super::{Event, Events};
use futures::channel::mpsc::UnboundedReceiver;
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Environment, ICoreWebView2Environment_Vtbl};
use windows::Win32::Foundation::{E_NOINTERFACE, E_NOTIMPL, E_POINTER, HWND, S_OK};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, PWSTR};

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
        Event::Cleared | Event::NotCleared { .. } => "(what the pages kept was cleared, or not, which is no end of the web view)",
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
}
