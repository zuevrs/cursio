//! The system's Quick Look panel started in the window's own process (`QLPreviewPanel`), where `qlmanage -p` is a program of its own with a window of its own: this
//! one is the panel that Finder shows, in front of the window it was asked from, which the arrows and Space and Escape work in and which comes back to the window when it
//! is put away.
//!
//! Nothing here reads a file or draws: the panel is the system's, it is given the URLs of the files that were found (`quicklook::found_in`, which says which are files
//! that are there) and asks for them one by one. It is only ever driven from the window's own thread (AppKit's rule for every window), so a call that is not made on that thread,
//! a panel that is not there or one that did not come on the screen answers `None`, and the caller starts the child program as before. A person has not yet looked at this panel
//! in a window of Cursio's: the caller starts it only where the switch says so (`quicklook::wants_the_panel`).

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{AllocAnyThread, DefinedClass, MainThreadMarker, define_class, msg_send};
use objc2_foundation::{NSObject, NSObjectProtocol, NSString};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

// The panel's class is in QuickLookUI (a framework of its own since macOS 12, and the app's least is 15): the program links the framework so that the class is there when it is asked for.
#[link(name = "QuickLookUI", kind = "framework")]
unsafe extern "C" {}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements and `Source` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "CursioQuickLookSource"]
    #[ivars = Vec<Retained<AnyObject>>]
    struct Source;

    unsafe impl NSObjectProtocol for Source {}

    impl Source {
        /// How many files the panel steps through.
        #[unsafe(method(numberOfPreviewItemsInPreviewPanel:))]
        fn count(&self, _panel: Option<&AnyObject>) -> isize {
            isize::try_from(self.ivars().len()).unwrap_or(0)
        }

        /// The file at `index`, as the URL that the panel reads (an `NSURL` is what it takes for a preview item).
        #[unsafe(method_id(previewPanel:previewItemAtIndex:))]
        fn item(&self, _panel: Option<&AnyObject>, index: isize) -> Option<Retained<AnyObject>> {
            usize::try_from(index).ok().and_then(|at| self.ivars().get(at).cloned())
        }
    }
);

impl Source {
    fn new(urls: Vec<Retained<AnyObject>>) -> Retained<Source> {
        let this = Source::alloc().set_ivars(urls);
        // SAFETY: `NSObject`'s `init` is its designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

std::thread_local! {
    /// What the panel was last given to ask: the panel does not keep its data source alive, so it is kept here for as long as the panel may ask it (the next press puts another in its place).
    static SOURCE: RefCell<Option<Retained<Source>>> = const { RefCell::new(None) };
}

/// The URL of a file, or none for a path that is not text (the panel is given none of those).
fn url_of(file: &Path) -> Option<Retained<AnyObject>> {
    let path = NSString::from_str(file.to_str()?);
    // SAFETY: `fileURLWithPath:` is given a string and answers a URL.
    unsafe { msg_send![objc2::class!(NSURL), fileURLWithPath: &*path] }
}

/// Puts the panel away when it is up in this process, and says whether it was (the key over an address does that before it fetches anything).
pub(super) fn put_away() -> bool {
    let Some(_on_the_window_thread) = MainThreadMarker::new() else { return false };
    // SAFETY: `sharedPreviewPanel` answers the one panel of the process or nil; the class is there since the program links its framework.
    let panel: Option<Retained<AnyObject>> = unsafe { msg_send![objc2::class!(QLPreviewPanel), sharedPreviewPanel] };
    let Some(panel) = panel else { return false };
    // SAFETY: `isVisible` is asked of a window.
    let up: Bool = unsafe { msg_send![&*panel, isVisible] };
    if !up.as_bool() {
        return false;
    }
    // SAFETY: `orderOut:` takes the sender, which is nobody here.
    unsafe {
        let _: () = msg_send![&*panel, orderOut: None::<&AnyObject>];
    }
    true
}

/// Shows these files in the system's panel in this process. `Some(true)` is a panel that is up for them, or one that was up and has been put away (a second press, as Finder's);
/// `None` is that no panel could be started here (not the window's thread, or a panel that did not come on the screen), and the caller starts the child program.
pub(super) fn show(files: &[PathBuf]) -> Option<bool> {
    let _on_the_window_thread = MainThreadMarker::new()?;
    // SAFETY: `sharedPreviewPanel` answers the one panel of the process or nil; the class is there since the program links its framework.
    let panel: Option<Retained<AnyObject>> = unsafe { msg_send![objc2::class!(QLPreviewPanel), sharedPreviewPanel] };
    let panel = panel?;
    // SAFETY: `isVisible` is asked of a window.
    let up: Bool = unsafe { msg_send![&*panel, isVisible] };
    if up.as_bool() {
        // SAFETY: `orderOut:` takes the sender, which is nobody here.
        unsafe {
            let _: () = msg_send![&*panel, orderOut: None::<&AnyObject>];
        }
        return Some(true);
    }
    let urls: Vec<Retained<AnyObject>> = files.iter().filter_map(|file| url_of(file)).collect();
    if urls.is_empty() {
        return None;
    }
    let source = Source::new(urls);
    // SAFETY: the panel is given a data source that answers the two questions it asks (`numberOfPreviewItemsInPreviewPanel:`, `previewPanel:previewItemAtIndex:`), is told to ask
    // them again, and is put in front as a window; the source is kept below for as long as the panel can ask it.
    let shown: Bool = unsafe {
        let _: () = msg_send![&*panel, setDataSource: &*source];
        let _: () = msg_send![&*panel, reloadData];
        let _: () = msg_send![&*panel, makeKeyAndOrderFront: None::<&AnyObject>];
        msg_send![&*panel, isVisible]
    };
    if !shown.as_bool() {
        return None;
    }
    SOURCE.with(|slot| *slot.borrow_mut() = Some(source));
    Some(true)
}
