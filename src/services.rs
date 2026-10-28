//! Finder's Open in Cursio (build84, c4): the app's answer to the service that `Info.plist` names (`NSServices`, written by `bundle.sh`).
//! Finder offers the entry for a folder in its Services menu; when it is chosen the system sends the message `openInCursio:userData:error:`
//! to the object that the app gave as its services provider, with the pasteboard that holds the folders. Their `file:` addresses go to the
//! queue that a folder dropped on the Dock icon goes through (`open_paths`), and from there to the window, which opens each as a tab as
//! `cursio PATH` does. What is read of an address is `open_door::path_of_url`, which has its own tests; what is here is the few lines that
//! need the system. A scripted run never gets here (`Shell::set_up_summoning` returns first).

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AllocAnyThread, MainThreadMarker, define_class, msg_send};
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSObject, NSObjectProtocol, NSString, ns_string};
use std::sync::Once;

/// The `file:` addresses on a pasteboard that a service was given: that of every item that has one.
fn urls_on(pasteboard: &AnyObject) -> Vec<String> {
    // SAFETY: `pasteboard` is the NSPasteboard that the system gave the service. `pasteboardItems` answers an array of NSPasteboardItem or
    // nil, `objectAtIndex:` is asked within its count, and `stringForType:` answers an NSString or nil. Nothing is kept past the call.
    unsafe {
        let items: Option<Retained<AnyObject>> = msg_send![pasteboard, pasteboardItems];
        let Some(items) = items else {
            return Vec::new();
        };
        let count: usize = msg_send![&*items, count];
        let mut urls = Vec::new();
        for at in 0..count {
            let item: Option<Retained<AnyObject>> = msg_send![&*items, objectAtIndex: at];
            let Some(item) = item else {
                continue;
            };
            let text: Option<Retained<NSString>> = msg_send![&*item, stringForType: ns_string!("public.file-url")];
            if let Some(text) = text {
                urls.push(text.to_string());
            }
        }
        urls
    }
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements and `Provider` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    struct Provider;

    unsafe impl NSObjectProtocol for Provider {}

    impl Provider {
        /// Finder's Open in Cursio: the pasteboard holds the folders that were chosen. The last word is where a service says why it could
        /// not do it; this one hands the folders over and has nothing to say.
        #[unsafe(method(openInCursio:userData:error:))]
        fn open_in_cursio(&self, pasteboard: Option<&AnyObject>, _user_data: Option<&NSString>, _error: *mut *mut AnyObject) {
            if let Some(pasteboard) = pasteboard {
                crate::open_paths::hand_over_urls(&urls_on(pasteboard));
            }
        }
    }
);

unsafe extern "C-unwind" {
    /// What `setServicesProvider:` does under its own name for the app, for a port of any name.
    fn NSRegisterServicesProvider(provider: Option<&AnyObject>, name: &NSString);
}

/// Gives the system the object that answers Finder's service. Once: a second window does not give it again.
pub fn install() {
    static ONCE: Once = Once::new();
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    ONCE.call_once(|| {
        let this = Provider::alloc().set_ivars(());
        // SAFETY: `NSObject`'s `init` is its designated initializer.
        let provider: Retained<Provider> = unsafe { msg_send![super(this), init] };
        let app = NSApplication::sharedApplication(mtm);
        let object: &AnyObject = &provider;
        // SAFETY: the app does not keep its services provider alive, so the provider is kept for as long as the app runs (it is leaked on
        // purpose). `setServicesProvider:` takes any object and listens under the name of the app, which is the executable's (`cursio`) and
        // not the one the plist names; so the provider is put at the port of the plist's name as well, whichever of the two the system asks.
        unsafe {
            let _: () = msg_send![&*app, setServicesProvider: object];
            // The name that the plist gives as the port of the service (`NSPortName`, written by `bundle.sh`).
            NSRegisterServicesProvider(Some(object), ns_string!("Cursio"));
        }
        std::mem::forget(provider);
    });
}
