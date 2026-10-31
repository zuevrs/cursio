//! Watching the system's light and dark, for the windows that follow it (`theme_light`, `theme_dark`; `build104` t1). `NSApplication`'s
//! `effectiveAppearance` is key-value observable and the windows' own look is forced by `macos::apply_appearance`, so it is the app's that
//! is watched, as `dock_icon` does for the icon. A change is sent to the shell as `summon::Command::SystemLook`, which asks each window
//! whether it follows (`Workspace::follow_system`). Only macOS tells; where nothing is watched, a window stays in the look it opened in.
//! A scripted run never gets here (`Shell::set_up_summoning` returns first): the script step `system` calls the shell's function itself.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AllocAnyThread, MainThreadMarker, define_class, msg_send};
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSObject, NSObjectProtocol, NSString, ns_string};
use std::ffi::c_void;
use std::sync::Once;

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements and `Watcher` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    struct Watcher;

    unsafe impl NSObjectProtocol for Watcher {}

    impl Watcher {
        /// The system's look changed.
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn look_changed(&self, _key: Option<&NSString>, _of: Option<&AnyObject>, _change: Option<&AnyObject>, _context: *mut c_void) {
            crate::summon::send(crate::summon::Command::SystemLook);
        }
    }
);

/// Tells the shell each time the Mac turns light or dark. Once: a second window does not watch again.
pub fn watch() {
    static ONCE: Once = Once::new();
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    ONCE.call_once(|| {
        let this = Watcher::alloc().set_ivars(());
        // SAFETY: `NSObject`'s `init` is its designated initializer.
        let watcher: Retained<Watcher> = unsafe { msg_send![super(this), init] };
        let app = NSApplication::sharedApplication(mtm);
        // SAFETY: key-value observing does not retain its observer, so the watcher is kept for as long as the app runs (it is leaked on
        // purpose); no option is asked for, as the look is read again when told; the context is not used.
        unsafe {
            let _: () = msg_send![&*app, addObserver: &*watcher, forKeyPath: ns_string!("effectiveAppearance"), options: 0usize, context: std::ptr::null_mut::<c_void>()];
        }
        std::mem::forget(watcher);
    });
}
