//! The entries that Cursio has in the Services menu of the Mac (build84, c4; b2582): the app's answer to the services that `Info.plist` names (`NSServices`, written by `bundle.sh`).
//! Finder offers `Open in Cursio` for a folder; when it is chosen the system sends the message `openInCursio:userData:error:` to the object that the app gave as its services
//! provider, with the pasteboard that holds the folders. Their `file:` addresses go to the queue that a folder dropped on the Dock icon goes through (`open_paths`), and from there to
//! the window, which opens each as a tab as `cursio PATH` does. Any program that has a selection of words offers `Ask the agent in Cursio` (`askInCursio:userData:error:`), and
//! Finder, or any program that picks files, offers `Attach to a Cursio Thread` (`attachToCursio:userData:error:`); both are read strictly (`deeplink::selection`, `deeplink::files`) and
//! go to the queue of the links, where the window opens a Thread of its own for them. Nothing is sent: the words land on the line of the Thread, the files go along with its next message.
//! What is read of an address is `open_door::path_of_url`, which has its own tests; what is here is the few lines that need the system. A scripted run never gets here
//! (`Shell::set_up_summoning` returns first), and the harness hands over what these two give (`services_ask`, `services_attach`).

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AllocAnyThread, MainThreadMarker, define_class, msg_send};
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSObject, NSObjectProtocol, NSString, ns_string};
use std::sync::Once;

/// The `file:` addresses on a pasteboard that a service was given: that of every item that has one.
pub(crate) fn urls_on(pasteboard: &AnyObject) -> Vec<String> {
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

/// The words on a pasteboard that a service was given: the text that was selected, as plain text, which the system's name for it is `public.utf8-plain-text` and the old one is
/// `open_door::OLD_TEXT_TYPE`. None where the pasteboard holds none.
pub(crate) fn text_on(pasteboard: &AnyObject) -> Option<String> {
    let old = NSString::from_str(crate::open_door::OLD_TEXT_TYPE);
    // SAFETY: `pasteboard` is the NSPasteboard that the system gave the service, and `stringForType:` answers an NSString or nil. Nothing is kept past the call.
    unsafe {
        for kind in [ns_string!("public.utf8-plain-text"), &*old] {
            let text: Option<Retained<NSString>> = msg_send![pasteboard, stringForType: kind];
            if let Some(text) = text {
                return Some(text.to_string());
            }
        }
    }
    None
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements and `Provider` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    pub(crate) struct Provider;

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

        /// Ask the agent in Cursio: the pasteboard holds the words that were selected in another program. They are read (`deeplink::selection`) and the window says in a sentence
        /// what it cannot take, so this one has nothing to say either.
        #[unsafe(method(askInCursio:userData:error:))]
        fn ask_in_cursio(&self, pasteboard: Option<&AnyObject>, _user_data: Option<&NSString>, _error: *mut *mut AnyObject) {
            let words = pasteboard.and_then(text_on).unwrap_or_default();
            crate::open_paths::hand_over_links([crate::deeplink::selection(&words)]);
        }

        /// Attach to a Cursio Thread: the pasteboard holds the files that were picked in another program.
        #[unsafe(method(attachToCursio:userData:error:))]
        fn attach_to_cursio(&self, pasteboard: Option<&AnyObject>, _user_data: Option<&NSString>, _error: *mut *mut AnyObject) {
            let urls = pasteboard.map(urls_on).unwrap_or_default();
            crate::open_paths::hand_over_links([crate::deeplink::files(&urls)]);
        }
    }
);

unsafe extern "C-unwind" {
    /// What `setServicesProvider:` does under its own name for the app, for a port of any name.
    fn NSRegisterServicesProvider(provider: Option<&AnyObject>, name: &NSString);
}

/// Gives the system the object that answers the services. Once: a second window does not give it again.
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

// What `bundle.sh` writes into Info.plist so that Finder and the Dock can hand a folder to the app, and the method that answers it (read from the plist and from this file).
#[cfg(test)]
mod plist_tests;
