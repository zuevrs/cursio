//! The icon of Cursio that a person drags into the list of System Settings (b5210). Screen Recording and Accessibility list the apps that were asked, and an app that macOS has not asked yet, or whose
//! entry went stale after an update, is not in the list: the person is left to find the plus under the list and pick Cursio in a file dialog, which is what people miss. On the page of permissions the
//! rows of those two carry a small tile of Cursio's own icon while the thing is not allowed, and the tile can be dragged out of the window into that list, as the app is dragged out of Finder.
//!
//! The tile is the app as a FILE: what is dragged is the folder of the app that this program runs from (`bundle_of`), so a program that does not run from an app (a build of the repository, a test) has no
//! tile. Nothing here asks macOS for anything or changes what it holds; the press on the button of the row stays what it was. A guide that follows the person into System Settings with a window of its
//! own was left out: it is more than this is worth.

use super::permissions_page::{Permission, Standing};
use super::*;
use std::path::{Path, PathBuf};

/// The side of the tile, in points: a hand wide, as the buttons of the row are.
const TILE: f32 = 28.0;

/// The sentence that is said after what a permission is for, on the rows that have the icon: where the icon goes. Asked for where it is drawn, as the language may change.
pub(super) fn drag_hint() -> &'static str {
    tr!("Not in the list? Drag the icon into it.")
}

/// Whether the row of a permission has the icon to drag: for the two whose lists take an app that is put in them (the screen and the mouse and keyboard), and only while the thing is not allowed. The
/// microphone and the banners list the apps that asked, and a person has no way to add one by hand.
pub(super) fn has_drag_icon(which: Permission, standing: Standing) -> bool {
    matches!(which, Permission::ScreenRecording | Permission::Accessibility) && matches!(standing, Standing::NotAllowed | Standing::NotAsked)
}

/// The app that the program at `exe` is part of: the nearest folder above it whose name ends in `.app`, which is what System Settings takes into its lists. None for a program that is not inside one.
pub(super) fn bundle_of(exe: &Path) -> Option<PathBuf> {
    exe.ancestors().skip(1).find(|folder| folder.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("app"))).map(Path::to_path_buf)
}

/// Starts the system's drag of the app at `bundle` from the press that is being handled; whether it began. Only a Mac has the drag.
pub(super) fn start(bundle: &Path, window: &Window) -> bool {
    #[cfg(target_os = "macos")]
    {
        native::start(bundle, window)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (bundle, window);
        false
    }
}

impl SettingsView {
    /// The tile to drag, or nothing: the row has it only while the thing is not allowed (`has_drag_icon`), when the program runs from an app, and when the Dock has an artwork to show. It is Cursio's own icon
    /// as the Dock wears it, with a hand over it, and a press on it starts the drag; it has no click of its own, for the button beside it is the click.
    pub(super) fn drag_icon(&self, which: Permission, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !has_drag_icon(which, self.permissions.of(which)) || self.permissions_system.bundle().is_none() {
            return None;
        }
        let tile = presets::icon_tile(self.config.app_icon_art, TILE)?;
        let id = which.drag_id();
        let handle = div()
            .id(id)
            .flex_none()
            .cursor_grab()
            .tooltip(widgets::tip(tr!("Drag into the list in System Settings"), Some(tr!("Use it if Cursio is not there.")), None, self.theme))
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                this.drag_app_out(window);
                cx.stop_propagation();
            }))
            .child(tile);
        Some(named(handle, move || id.to_string()).into_any_element())
    }

    /// A press on the tile: the system's drag of the app begins, if there is an app to drag.
    pub(super) fn drag_app_out(&mut self, window: &Window) -> bool {
        match self.permissions_system.bundle() {
            Some(bundle) => self.permissions_system.drag_out(&bundle, window),
            None => false,
        }
    }
}

/// The system's drag of a file out of the window (`beginDraggingSessionWithItems:event:source:` of the window's view), made from the raw calls that the program uses for the rest of AppKit.
#[cfg(target_os = "macos")]
mod native {
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::AnyObject;
    use objc2::{AllocAnyThread, MainThreadMarker, class, define_class, extern_protocol, msg_send};
    use objc2_app_kit::{NSApplication, NSEventType, NSView, NSWorkspace};
    use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::cell::RefCell;
    use std::path::Path;

    /// The side of the picture that follows the pointer while the app is dragged, in points.
    const IMAGE: f64 = 64.0;

    /// What a drop may do with the app: copy it or link to it, or whatever the list that takes it does (Generic). Never move it and never delete it: the app is the person's, and it stays where it is.
    const MAY: usize = 1 | 2 | 4;

    extern_protocol!(
        /// The protocol of AppKit that the source of a drag keeps (`NSDraggingSource`), told here so that `Source` can say to the system that it answers the one question the protocol asks.
        ///
        /// # Safety
        ///
        /// The name is that of AppKit's protocol, which inherits from the protocol of `NSObject`, and a type that implements this is an object that keeps it.
        #[allow(clippy::missing_safety_doc)]
        unsafe trait NSDraggingSource: NSObjectProtocol {
            // SAFETY: the selector and the types are those of the protocol's header: the session and the context come in, the operations that a drop may do go out.
            #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
            fn operations(&self, session: Option<&AnyObject>, context: isize) -> usize;
        }
    );

    define_class!(
        // SAFETY: `NSObject` has no subclassing requirements and `Source` does not implement `Drop`.
        #[unsafe(super(NSObject))]
        #[name = "CursioDragSource"]
        struct Source;

        unsafe impl NSObjectProtocol for Source {}

        // SAFETY: the one required method of the protocol is answered, with the types of its header.
        unsafe impl NSDraggingSource for Source {
            #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
            fn operations(&self, _session: Option<&AnyObject>, _context: isize) -> usize {
                MAY
            }
        }
    );

    impl Source {
        fn new() -> Retained<Source> {
            let this = Source::alloc().set_ivars(());
            // SAFETY: `NSObject`'s `init` is its designated initializer.
            unsafe { msg_send![super(this), init] }
        }
    }

    std::thread_local! {
        /// The source of the drag that is running or ran last: the session does not keep its source alive, so it is held here until the next press puts another in its place.
        static SOURCE: RefCell<Option<Retained<Source>>> = const { RefCell::new(None) };
    }

    /// Begins the drag of the app at `bundle`, with the app's own icon under the pointer, from the press of the left button that the window is handling. Nothing is begun, and `false` is the answer, when this
    /// is not the window's thread, the window has no view, or what is being handled is not a press or a drag of the left button (AppKit refuses a drag from any other event).
    pub(super) fn start(bundle: &Path, window: &gpui_kit::Window) -> bool {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let Ok(handle) = HasWindowHandle::window_handle(window) else {
            return false;
        };
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return false;
        };
        // SAFETY: GPUI's handle points at the window's live NSView, and this runs on the main thread.
        let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        let Some(event) = NSApplication::sharedApplication(mtm).currentEvent() else {
            return false;
        };
        if !matches!(event.r#type(), NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged) {
            return false;
        }
        let Some(path) = bundle.to_str() else {
            return false;
        };
        let path = NSString::from_str(path);
        // Both classes belong to the frameworks that the program is linked to, so the lookup finds them wherever the window can be drawn.
        let (urls, items) = (class!(NSURL), class!(NSDraggingItem));
        // SAFETY: `fileURLWithPath:` is given a string and answers a URL, which is what an `NSDraggingItem` takes as its writer to the pasteboard (`initWithPasteboardWriter:`); `setDraggingFrame:contents:` takes a
        // rectangle in the coordinates of the view that begins the drag and the picture that is drawn there; `convertPoint:fromView:` with no view turns the point of the window into the view's own.
        // `beginDraggingSessionWithItems:event:source:` takes the array of items, the event of the press and the source, which answers the one question that it asks.
        let session = unsafe {
            let url: Option<Retained<AnyObject>> = msg_send![urls, fileURLWithPath: &*path];
            let Some(url) = url else {
                return false;
            };
            let allocated: Allocated<AnyObject> = msg_send![items, alloc];
            let item: Option<Retained<AnyObject>> = msg_send![allocated, initWithPasteboardWriter: &*url];
            let Some(item) = item else {
                return false;
            };
            let icon = NSWorkspace::sharedWorkspace().iconForFile(&path);
            let pressed: NSPoint = msg_send![view, convertPoint: event.locationInWindow(), fromView: None::<&NSView>];
            let frame = NSRect::new(NSPoint::new(pressed.x - IMAGE / 2.0, pressed.y - IMAGE / 2.0), NSSize::new(IMAGE, IMAGE));
            let _: () = msg_send![&*item, setDraggingFrame: frame, contents: &*icon];
            let source = Source::new();
            // The source answers what the system is about to ask of it: a build with the checks on finds out here that it does not, and not in the middle of a drag.
            debug_assert_eq!(NSDraggingSource::operations(&*source, None, 0), MAY);
            let began: Option<Retained<AnyObject>> =
                msg_send![view, beginDraggingSessionWithItems: &*NSArray::from_retained_slice(&[item]), event: &*event, source: &*source];
            began.map(|_| source)
        };
        match session {
            Some(source) => {
                SOURCE.with(|slot| *slot.borrow_mut() = Some(source));
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_is_the_nearest_folder_above_the_program_that_ends_in_app() {
        assert_eq!(bundle_of(Path::new("/Applications/Cursio.app/Contents/MacOS/cursio")), Some(PathBuf::from("/Applications/Cursio.app")));
        assert_eq!(
            bundle_of(Path::new("/Users/me/Applications/Cursio Alpha.APP/Contents/MacOS/cursio")),
            Some(PathBuf::from("/Users/me/Applications/Cursio Alpha.APP")),
            "the ending is read in any case and the name may have a space"
        );
        assert_eq!(
            bundle_of(Path::new("/Applications/Outer.app/Contents/Resources/Inner.app/Contents/MacOS/cursio")),
            Some(PathBuf::from("/Applications/Outer.app/Contents/Resources/Inner.app")),
            "the nearest one is the app that the program is part of"
        );
    }

    #[test]
    fn a_program_that_does_not_run_from_an_app_has_none_and_the_program_itself_is_never_the_app() {
        assert_eq!(bundle_of(Path::new("/tmp/target/release/cursio")), None);
        assert_eq!(bundle_of(Path::new("/Users/me/app/cursio")), None, "a folder called `app` is not an app");
        assert_eq!(bundle_of(Path::new("/Users/me/Cursio.app")), None, "a file or folder that is the program itself is not above it");
        assert_eq!(bundle_of(Path::new("cursio")), None);
        assert_eq!(bundle_of(Path::new("")), None);
    }

    #[test]
    fn only_the_screen_and_the_mouse_and_keyboard_have_the_icon_and_only_while_they_are_not_allowed() {
        for which in Permission::ALL {
            for standing in [Standing::Allowed, Standing::NotAllowed, Standing::NotAsked, Standing::Unknown] {
                let want = matches!(which, Permission::ScreenRecording | Permission::Accessibility) && matches!(standing, Standing::NotAllowed | Standing::NotAsked);
                assert_eq!(has_drag_icon(which, standing), want, "{which:?} {standing:?}");
            }
        }
    }

    #[test]
    fn the_icon_of_each_permission_is_known_to_a_script_by_a_name_of_its_own() {
        let names: Vec<&str> = Permission::ALL.iter().map(|which| which.drag_id()).collect();
        for (which, name) in Permission::ALL.iter().zip(&names) {
            assert_eq!(*name, format!("permission-{}-drag", which.word()));
        }
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len(), "no two share a name: {names:?}");
    }
}
