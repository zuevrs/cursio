//! The Dock's icon, light on a light Mac and dark on a dark one. A plain `.icns` does not change with the look, so the app
//! sets its own Dock icon from the bundle's Resources: once at its start, and again each time the system's look changes
//! (`NSApplication.effectiveAppearance` is key-value observable; the windows' own look is forced by `macos::apply_appearance`
//! and does not follow the system, so it is the app's that is watched). The two files are drawn by `icon/make_icon.py` and put
//! in Resources by `bundle.sh`. Outside a bundle (`cargo run`) there is no such file and the Dock keeps what it has; and when the
//! bundle names an icon of the new form (`CFBundleIconName`, from Icon Composer) the system follows the look by itself, so this
//! does nothing. A scripted run never gets here (`Shell::set_up_summoning` returns first).

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AllocAnyThread, MainThreadMarker, define_class, msg_send};
use objc2_app_kit::{NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSImage};
use objc2_foundation::{NSArray, NSBundle, NSObject, NSObjectProtocol, NSString, ns_string};
use std::ffi::c_void;
use std::sync::Once;

/// The file in the bundle's Resources, without its `.icns`, that the Dock shows when the Mac is `dark`.
pub fn app_icon_for(dark: bool) -> &'static str {
    if dark { "AppIconDark" } else { "AppIcon" }
}

/// Puts the Dock's icon right for the look the Mac has now. Nothing is done when the file is not there.
fn set_icon(mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: the two names are the system's own statics. `bestMatch` is how a look is told from the others (high contrast
    // and the vibrant looks included), and the list holds the two that Cursio has an icon for.
    let dark = unsafe {
        let looks = NSArray::from_slice(&[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]);
        let best = app.effectiveAppearance().bestMatchFromAppearancesWithNames(&looks);
        best.is_some_and(|name| name.isEqualToString(NSAppearanceNameDarkAqua))
    };
    let name = NSString::from_str(app_icon_for(dark));
    let Some(path) = NSBundle::mainBundle().pathForResource_ofType(Some(&name), Some(ns_string!("icns"))) else {
        return;
    };
    if let Some(image) = NSImage::initWithContentsOfFile(NSImage::alloc(), &path) {
        // SAFETY: a live image, set from the main thread.
        unsafe { app.setApplicationIconImage(Some(&image)) };
    }
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements and `Watcher` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    struct Watcher;

    unsafe impl NSObjectProtocol for Watcher {}

    impl Watcher {
        /// The system's look changed.
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn look_changed(&self, _key: Option<&NSString>, _of: Option<&AnyObject>, _change: Option<&AnyObject>, _context: *mut c_void) {
            if let Some(mtm) = MainThreadMarker::new() {
                set_icon(mtm);
            }
        }
    }
);

/// Sets the Dock's icon now, and again whenever the Mac changes its look. Once: a second window does not watch again.
pub fn follow_appearance() {
    static ONCE: Once = Once::new();
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    ONCE.call_once(|| {
        if NSBundle::mainBundle().objectForInfoDictionaryKey(ns_string!("CFBundleIconName")).is_some() {
            return;
        }
        set_icon(mtm);
        let this = Watcher::alloc().set_ivars(());
        // SAFETY: `NSObject`'s `init` is its designated initializer.
        let watcher: Retained<Watcher> = unsafe { msg_send![super(this), init] };
        let app = NSApplication::sharedApplication(mtm);
        // SAFETY: key-value observing does not retain its observer, so the watcher is kept for as long as the app runs (it is
        // leaked on purpose); no option is asked for, as the look is read again when told; the context is not used.
        unsafe {
            let _: () = msg_send![&*app, addObserver: &*watcher, forKeyPath: ns_string!("effectiveAppearance"), options: 0usize, context: std::ptr::null_mut::<c_void>()];
        }
        std::mem::forget(watcher);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three places that must agree on the names: this module, the files `icon/make_icon.py` draws and the lines of
    /// `bundle.sh` that put them in Resources.
    #[test]
    fn a_dark_mac_gets_the_dark_icon_and_both_files_are_made_and_bundled_under_those_names() {
        assert_eq!(app_icon_for(false), "AppIcon");
        assert_eq!(app_icon_for(true), "AppIconDark");
        let root = env!("CARGO_MANIFEST_DIR");
        let bundle = std::fs::read_to_string(format!("{root}/bundle.sh")).expect("bundle.sh");
        for dark in [false, true] {
            let name = app_icon_for(dark);
            assert!(std::path::Path::new(&format!("{root}/icon/{name}.icns")).is_file(), "icon/{name}.icns is drawn");
            assert!(bundle.contains(&format!("Resources/{name}.icns")), "bundle.sh puts {name}.icns in Resources");
        }
    }
}
