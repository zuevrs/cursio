//! The layer of the window that the pages stand in, on Windows: the window's own composition (GPUI Fast draws a Windows window with DirectComposition) makes a native surface, which is one
//! visual with a rectangle clip, and a web view hangs its content on that visual. This file is the container and nothing more: it takes the window into composition, makes the surface, hands
//! out its visual, and puts the surface in a rectangle of the window or takes it away. What stands in the surface is the business of the other files of this folder.
//!
//! WHOSE DIRECTCOMPOSITION DEVICE MAKES THE PAGE'S ROOT VISUAL: the window's. The page hangs on the visual of the native surface that GPUI Fast's composition makes on its own device
//! (`create_native_surface`), and not on a visual of a device that Cursio would make itself and give the window as an external surface (`create_external_gpu_surface`). Why, with what was measured by
//! pictures taken from outside the window (PrintWindow, a screen of 125 percent):
//!  - The window's device draws what hangs on its surface as soon as it commits, and the window commits it whenever it moves a surface and whenever it sets the order of its surfaces. With the page
//!    hung and no commit none of its 350000 pixels is there; after `commit` it is whole, 700 by 500 at 50, 50, and a change of the page after that (a script turned it red) is drawn with no other commit.
//!  - A visual of a device of Cursio's own is taken in (`AddVisual` says Ok) but is not drawn until Cursio's own device commits after each time the window sets the order of its surfaces (it removes every
//!    visual and adds them again, and commits only its own device), and the window says nothing after that. With the commit done in the surface's `set_bounds`, as the window's own surface does it, none of the
//!    page was there in the three pictures where it was to be (shown, shown again, moved and made bigger); with a commit by a timer every 100 ms it was whole. So a page on a device of Cursio's own is missing
//!    from every move of its card until the next commit by the timer (how long that is to the eye was not measured), and a timer must run for as long as the page does.
//!
//! The costs of this answer are the two failures of GPUI Fast below: a surface cannot be hidden by its own opacity or removed from the window's composition (the surface of a tab that is closed is left
//! empty, and is the next tab's to use), and a lost graphics device that is made again with a native surface alive ends the program, by the code (a real reset was not tried).
//! The way back is the other route: a device of Cursio's own (`DCompositionCreateDevice3` asked for `IDCompositionDesktopDevice`, on a graphics device of its own) and an external surface for each page.
//! Measured: its `set_visible(false)` and `set_visible(true)` (opacity by `IDCompositionVisual3`) took the page away and gave it back (none of the pixels, then all of them), and `remove_surface` took the
//! surface out of the composition (Ok). With no native surface alive the rebuild's `rebind` has nothing to fail on. It costs the timer and the gap that are said above. It is the one to take if GPUI Fast is
//! not mended and a lost device must not end the program.
//!
//! HOW A SURFACE IS HIDDEN. Not by its own `set_visible(false)`, which fails: GPUI Fast turns the opacity of a visual by a cast to `IDCompositionVisual3`, and the visuals of the window's device answer
//! `IDCompositionVisual` and nothing newer (measured on Windows 11, build 26200: the surface's visual says E_NOINTERFACE, 0x80004002, to `IDCompositionVisual2` and to `IDCompositionVisual3`, and
//! `set_visible(false)` says it too). A page is hidden by what the layer can do, and both ways are done; each was measured alone, with pictures taken from outside the window (PrintWindow, a screen of
//! 125 percent): with the surface's rectangle emptied (`take_away`) and the web view not told anything, none of the 350000 pixels of the page is there and the card's own grey is; with only the web
//! view told `SetIsVisible(false)` and the rectangle kept, none is there either; put back or shown again, the page is whole (700 by 500 pixels at 50, 50). `place` says why both are done. It cannot be
//! mended from this side: a surface of a device of Cursio's own has a `set_visible` that works (measured, by the same pictures), but that is another route, with costs of its own.
//!
//! FOR THE MAKER OF GPUI FAST (gpui-fast-windows 0.1.12, `fast/composition.rs`). `Portal::set_visible` and `PortalState::rebind` cast the visual to `IDCompositionVisual3` with no way out, and the
//! composition device is made by `DCompositionCreateDevice` (`directx_renderer.rs:1312`), whose visuals do not answer it here. So: (1) `set_visible(false)` fails; (2) `WindowComposition::remove_surface`
//! hides with `set_visible(false)?` first (gpui-fast `fast/composition.rs:1039`) and gives up with the same error (measured), so a native surface can never be removed; (3) by the code, a rebuild after
//! a lost graphics device fails in `rebind` before any callback is told, is made five times, and ends in the `panic!("Device lost")` of `events.rs:1331`, as long as one native surface is alive.
//! Two ways to mend it, each checked here on a device that a program made itself and not on GPUI Fast's own: opacity by an effect group (`IDCompositionDevice::CreateEffectGroup`, `SetOpacity2(0.0)`,
//! `visual.SetEffect`: all Ok on a first-version device), or the device made by `DCompositionCreateDevice3` asked for `IDCompositionDesktopDevice` (asked for `IDCompositionDevice3` or `IDCompositionDevice2` it says
//! E_NOINTERFACE), whose visuals answer `IDCompositionVisual3` and take `SetOpacity2`. In either case `rebind` should not fail for the sake of opacity.

use super::mouse::{Mouse, Wheel, unhandled};
use gpui_kit::{Bounds, DevicePixels, Pixels, PlatformInput, PlatformSurfaceAttachment, Window, WindowCompositionSurface, point, size};
use std::any::Any;
use std::rc::Rc;
use windows::core::IUnknown;

/// The setting that makes GPUI Fast draw a window without DirectComposition. It reads exactly `true` or `1`, and any other value leaves composition on.
const DISABLE_COMPOSITION: &str = "GPUI_DISABLE_DIRECT_COMPOSITION";

/// Whether a window of this process can be drawn in layers, as far as that is known before a window is asked: the setting above is not on.
pub fn composition() -> bool {
    composition_allowed(std::env::var(DISABLE_COMPOSITION).ok().as_deref())
}

fn composition_allowed(setting: Option<&str>) -> bool {
    !matches!(setting, Some("true" | "1"))
}

/// `bounds` (the window's points) in the window's device pixels at `scale`. The edges are rounded and the size is what lies between them, so two cards that touch in points touch in pixels;
/// rounding the size by itself (what `Bounds::to_device_pixels` does) can leave a card's far edge a pixel beyond where the next card starts.
pub(super) fn device_bounds(bounds: Bounds<Pixels>, scale: f32) -> Bounds<DevicePixels> {
    let edge = |points: Pixels| (points.as_f32() * scale).round() as i32;
    let (left, top) = (edge(bounds.origin.x), edge(bounds.origin.y));
    let (right, bottom) = (edge(bounds.origin.x + bounds.size.width), edge(bounds.origin.y + bounds.size.height));
    Bounds { origin: point(DevicePixels(left), DevicePixels(top)), size: size(DevicePixels(right - left), DevicePixels(bottom - top)) }
}

/// The surface is put in `bounds`. False where it does not take the rectangle.
pub(super) fn put(surface: &dyn PlatformSurfaceAttachment, bounds: Bounds<DevicePixels>) -> bool {
    surface.set_bounds(bounds).is_ok()
}

/// The surface is taken away: its rectangle is emptied where it stands, and nothing of what hangs on it is seen. Its opacity is not asked for, because GPUI Fast turns a surface's opacity by a cast of
/// the visual to `IDCompositionVisual3`, which the visuals of the composition device that it makes do not answer (`set_visible(false)` fails with E_NOINTERFACE). A surface that does not take the
/// rectangle stays as it was; there is nothing else to do.
pub(super) fn take_away(surface: &dyn PlatformSurfaceAttachment) {
    let _ = surface.set_bounds(Bounds { origin: surface.bounds().origin, size: size(DevicePixels(0), DevicePixels(0)) });
}

/// Has the window's composition commit what is hung on the surface: the surface's rectangle is changed (one pixel wider) and put back at once. A web view that is hung on the surface's visual
/// (`put_RootVisualTarget`) shows nothing until the device that made the visual commits, and the program cannot commit it. The window's composition does it each time a surface is given a rectangle
/// that is not the one it has, and does not touch the visual when the rectangle is the same; so the rectangle is the one thing that a program can change to make it commit. A page that changes
/// after that needs no more commits: measured with a script that turned the page's colour, which was drawn with no other commit (a scroll and another site were not tried).
///
/// WHY A WIGGLE AND NOT A HOOK. A commit of its own would be a call in GPUI Fast: a method of the surface's attachment, or a hook after the order of the surfaces is set. The attachment has none, and the
/// crate is one that Cursio takes as it is and cannot change. The wiggle asks only what the attachment offers, costs two commits of a device that commits at every frame that moves a card anyway, and
/// is done once for each page, when it is hung. Where GPUI Fast gets such a call, this is the one place that changes.
pub(super) fn commit(surface: &dyn PlatformSurfaceAttachment) {
    let at = surface.bounds();
    let wider = Bounds { origin: at.origin, size: size(DevicePixels(at.size.width.0 + 1), at.size.height) };
    let _ = surface.set_bounds(wider);
    let _ = surface.set_bounds(at);
}

/// The visual that a surface's handle is: an `IUnknown`, as GPUI Fast hands it out (the Mac's layer hands out a number, an `NSView`).
pub(super) fn visual_of(handle: Box<dyn Any>) -> Result<IUnknown, String> {
    handle.downcast::<IUnknown>().map(|visual| *visual).map_err(|_| "the native view's handle is not a DirectComposition visual".to_string())
}

/// What a surface calls when the window's composition has rebuilt it: it is given the surface's new handle, and answers whether the rebuild may go on.
pub(super) type Rebuilt = Rc<dyn Fn(Box<dyn Any>) -> gpui_kit::Result<()>>;

/// Asks the window's composition to say when it has rebuilt the surface. After the graphics device is lost and made again (the driver is reset, a graphics card is taken out), GPUI Fast makes the
/// visual of every native surface anew on the new device, and tells each surface's callback, with the surface's new handle, before it sets the order of its surfaces and commits. `then` is called with the new
/// visual. False where the surface does not take a callback.
///
/// The callback answers `Ok` to everything it is given. GPUI Fast makes the rebuild again when a step fails (five times, a tenth of a second apart) and ends the program with a panic when the last one has failed,
/// and a page that is not hung on its new visual is a lesser harm than that.
pub(super) fn on_recreated(surface: &dyn PlatformSurfaceAttachment, then: impl Fn(IUnknown) + 'static) -> bool {
    let callback: Rebuilt = Rc::new(move |handle| {
        match visual_of(handle) {
            Ok(visual) => then(visual),
            Err(why) => log::warn!("the rebuilt native view has no visual: {why}"),
        }
        Ok(())
    });
    surface.set_compositor_recreated_callback(callback).is_ok()
}

/// The container of the pages in the window's composition: the native surface that the window gives.
pub struct Surface(WindowCompositionSurface);

impl Surface {
    /// Takes the window into composition and makes the surface; the visual is what a web view is rooted on. The surface is given the mouse: what the window's composition forwards to it (the buttons, the moves,
    /// the wheel and the leaving of the pointer, with a drag held by the surface that it began on) goes to `mouse`, which sends it to the page in front (a surface is the next tab's when its tab is closed, so the
    /// handler is the mouse's and not a page's). A step can fail (the setting above is on, or the window has no DirectComposition), and the window then keeps its pictures.
    pub fn new(window: &Window, mouse: &Rc<Mouse>) -> Result<(Surface, IUnknown), String> {
        let composition = window.enable_window_composition().map_err(|error| format!("the window cannot hold a native view: {error}"))?;
        let surface = composition.create_native_surface().map_err(|error| format!("the native view could not be made: {error}"))?;
        let handle = surface.platform_surface().and_then(|surface| surface.platform_handle()).map_err(|error| format!("the native view has no handle: {error}"))?;
        // The surface keeps the handler for as long as the window lives, and the mouse must not live for that long because of it.
        let mouse = Rc::downgrade(mouse);
        let handler = move |event: &PlatformInput| match mouse.upgrade() {
            Some(mouse) => mouse.input(event, &Wheel::system),
            None => unhandled(),
        };
        composition.on_input(surface.id(), handler).map_err(|error| format!("the native view could not be given the mouse: {error}"))?;
        Ok((Surface(surface), visual_of(handle)?))
    }

    /// What the surface is put in a rectangle by and taken away by (`put`, `take_away`), as the window's composition gives it. None when the window has nothing of the kind for it.
    pub fn attachment(&self) -> Option<&dyn PlatformSurfaceAttachment> {
        self.0.platform_surface().ok()
    }
}

/// A COM object to stand for a surface's visual in the tests of this folder: all that is asked of a visual is that it is an `IUnknown`.
#[cfg(test)]
pub(super) fn some_object() -> IUnknown {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
    // SAFETY: a stream on memory that it allocates itself (a null handle) and frees with its last reference; nothing else is touched.
    let stream = unsafe { CreateStreamOnHGlobal(HGLOBAL::default(), true) }.expect("a stream on memory");
    stream.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{Point, px};
    use std::cell::{Cell, RefCell};

    /// What the window's composition keeps of a native surface: its rectangle, and every call it was given, in order. It refuses the rectangle where it is told to, as a visual that the
    /// system cannot place does.
    struct Stand {
        bounds: Cell<Bounds<DevicePixels>>,
        calls: RefCell<Vec<String>>,
        rects: RefCell<Vec<Bounds<DevicePixels>>>,
        refuses: Cell<bool>,
        handle_is_a_visual: Cell<bool>,
        refuses_callback: Cell<bool>,
        callback: RefCell<Option<Rebuilt>>,
    }

    impl Stand {
        fn new() -> Stand {
            Stand { bounds: Cell::new(Bounds::default()), calls: RefCell::new(Vec::new()), rects: RefCell::new(Vec::new()), refuses: Cell::new(false), handle_is_a_visual: Cell::new(true), refuses_callback: Cell::new(false), callback: RefCell::new(None) }
        }

        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }
    }

    impl PlatformSurfaceAttachment for Stand {
        fn set_bounds(&self, bounds: Bounds<DevicePixels>) -> gpui_kit::Result<()> {
            self.calls.borrow_mut().push("bounds".to_string());
            self.rects.borrow_mut().push(bounds);
            if self.refuses.get() {
                return Err(std::io::Error::other("the system does not take the rectangle").into());
            }
            self.bounds.set(bounds);
            Ok(())
        }

        fn bounds(&self) -> Bounds<DevicePixels> {
            self.bounds.get()
        }

        fn set_parent_origin(&self, _origin: Point<DevicePixels>) -> gpui_kit::Result<()> {
            Ok(())
        }

        fn set_visible(&self, visible: bool) -> gpui_kit::Result<()> {
            self.calls.borrow_mut().push(format!("visible {visible}"));
            Ok(())
        }

        fn platform_handle(&self) -> gpui_kit::Result<Box<dyn Any>> {
            if self.handle_is_a_visual.get() { Ok(Box::new(some_object())) } else { Ok(Box::new(0x1000_usize)) }
        }

        fn set_compositor_recreated_callback(&self, callback: Rebuilt) -> gpui_kit::Result<()> {
            if self.refuses_callback.get() {
                return Err(std::io::Error::other("the surface keeps no callback").into());
            }
            *self.callback.borrow_mut() = Some(callback);
            Ok(())
        }

        /// What GPUI Fast's surface does when the composition has rebuilt it: its callback is called with the surface's handle.
        fn compositor_recreated(&self, _platform_context: &dyn Any) -> gpui_kit::Result<()> {
            let callback = self.callback.borrow().clone();
            if let Some(callback) = callback {
                callback(self.platform_handle()?)?;
            }
            Ok(())
        }
    }

    fn device(x: i32, y: i32, width: i32, height: i32) -> Bounds<DevicePixels> {
        Bounds { origin: point(DevicePixels(x), DevicePixels(y)), size: size(DevicePixels(width), DevicePixels(height)) }
    }

    fn points(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds { origin: point(px(x), px(y)), size: size(px(width), px(height)) }
    }

    #[test]
    fn composition_is_off_only_where_gpui_fast_turns_it_off() {
        assert!(composition_allowed(None));
        for on in ["true", "1"] {
            assert!(!composition_allowed(Some(on)), "{on:?} turns composition off");
        }
        for not_on in ["", "0", "false", "TRUE", "yes", " 1", "1 "] {
            assert!(composition_allowed(Some(not_on)), "{not_on:?} leaves composition on, as it does in GPUI Fast");
        }
    }

    #[test]
    fn a_card_is_the_same_rectangle_at_100_125_and_150_percent() {
        let card = points(40.0, 40.0, 560.0, 400.0);
        assert_eq!(device_bounds(card, 1.0), device(40, 40, 560, 400));
        assert_eq!(device_bounds(card, 1.25), device(50, 50, 700, 500));
        assert_eq!(device_bounds(card, 1.5), device(60, 60, 840, 600));
    }

    #[test]
    fn the_edges_are_rounded_and_not_the_size() {
        // At 125 percent a card 2 points wide that starts at 10 points is 2.5 pixels wide from 12.5: its edges are at 13 and 15. Rounding the width by itself gives 3, an edge at 16.
        assert_eq!(device_bounds(points(10.0, 10.0, 2.0, 2.0), 1.25), device(13, 13, 2, 2));
    }

    /// The scales that a PC offers, 100 to 300 percent in steps of 25: a card of whole points at a place of whole points is a whole number of pixels with its edges where the scale puts them, and two cards that
    /// touch in points touch in pixels, at every one of them and not at 100, 125 and 150 percent only.
    #[test]
    fn a_card_keeps_its_edges_and_touches_the_next_at_every_scale_that_a_pc_offers() {
        for scale in [1.0_f32, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
            let whole = |points: f32| (points * scale) as i32;
            assert_eq!(device_bounds(points(40.0, 40.0, 560.0, 400.0), scale), device(whole(40.0), whole(40.0), whole(560.0), whole(400.0)), "scale {scale}");
            for width in [100.1_f32, 100.3, 100.5, 100.7, 333.3, 359.9] {
                let left = device_bounds(points(7.3, 0.0, width, 10.0), scale);
                let right = device_bounds(points(7.3 + width, 0.0, 91.7, 10.0), scale);
                assert_eq!(left.origin.x + left.size.width, right.origin.x, "scale {scale}, width {width}");
            }
        }
    }

    #[test]
    fn two_cards_that_touch_in_points_touch_in_pixels() {
        for scale in [1.0_f32, 1.25, 1.5] {
            for width in [100.1_f32, 100.3, 100.5, 100.7, 333.3, 359.9] {
                let left = device_bounds(points(7.3, 0.0, width, 10.0), scale);
                let right = device_bounds(points(7.3 + width, 0.0, 91.7, 10.0), scale);
                assert!(right.origin.x > left.origin.x, "the second card is to the right of the first at scale {scale}, width {width}");
                assert_eq!(left.origin.x + left.size.width, right.origin.x, "scale {scale}, width {width}");
            }
        }
    }

    #[test]
    fn showing_puts_the_rectangle_in_device_pixels_and_leaves_the_opacity_alone() {
        let stand = Stand::new();
        assert!(put(&stand, device(50, 50, 700, 500)));
        assert_eq!(stand.bounds(), device(50, 50, 700, 500));
        // The layer cannot hide a visual by its opacity on a device of the first version (the cast to `IDCompositionVisual3` fails), so nothing is asked of the opacity at all.
        assert_eq!(stand.calls(), ["bounds"]);
    }

    #[test]
    fn hiding_empties_the_rectangle_where_it_stood_and_it_comes_back_as_asked() {
        let stand = Stand::new();
        assert!(put(&stand, device(50, 50, 700, 500)));
        take_away(&stand);
        assert_eq!(stand.bounds(), device(50, 50, 0, 0));
        assert!(put(&stand, device(50, 50, 700, 500)));
        assert_eq!(stand.bounds(), device(50, 50, 700, 500));
        assert_eq!(stand.calls(), ["bounds", "bounds", "bounds"]);
    }

    #[test]
    fn a_surface_that_does_not_take_the_rectangle_is_not_shown() {
        let stand = Stand::new();
        stand.refuses.set(true);
        assert!(!put(&stand, device(1, 2, 3, 4)), "the surface was not put anywhere, and the layer does not say that it was");
        take_away(&stand);
        assert_eq!(stand.bounds(), Bounds::default());
        assert_eq!(stand.calls(), ["bounds", "bounds"], "the surface was asked both times, and nothing else of it");
    }

    #[test]
    fn a_commit_is_a_rectangle_one_pixel_wider_that_is_put_back_at_once() {
        let stand = Stand::new();
        assert!(put(&stand, device(50, 50, 700, 500)));
        stand.rects.borrow_mut().clear();
        commit(&stand);
        assert_eq!(*stand.rects.borrow(), [device(50, 50, 701, 500), device(50, 50, 700, 500)], "a rectangle that is not the one the surface has, and then the one it had");
        assert_eq!(stand.bounds(), device(50, 50, 700, 500));
    }

    #[test]
    fn a_surface_that_does_not_take_the_rectangle_is_not_made_to_commit_and_nothing_fails() {
        let stand = Stand::new();
        stand.refuses.set(true);
        commit(&stand);
        assert_eq!(stand.bounds(), Bounds::default());
        assert_eq!(stand.calls(), ["bounds", "bounds"]);
    }

    #[test]
    fn the_callback_is_given_the_surfaces_new_visual() {
        let stand = Stand::new();
        let seen = Rc::new(Cell::new(0));
        let counted = Rc::clone(&seen);
        assert!(on_recreated(&stand, move |_visual| counted.set(counted.get() + 1)));
        stand.compositor_recreated(&()).expect("a rebuild is told to its surface");
        assert_eq!(seen.get(), 1);
    }

    #[test]
    fn the_callback_never_fails_the_rebuild_of_the_composition() {
        // A step of the rebuild that fails is made again, and the program ends with a panic when the last try has failed: the callback answers Ok to whatever it is given.
        let stand = Stand::new();
        stand.handle_is_a_visual.set(false);
        let seen = Rc::new(Cell::new(0));
        let counted = Rc::clone(&seen);
        assert!(on_recreated(&stand, move |_visual| counted.set(counted.get() + 1)));
        assert!(stand.compositor_recreated(&()).is_ok());
        assert_eq!(seen.get(), 0, "a handle that is not a visual is not handed on");
    }

    #[test]
    fn a_surface_that_does_not_take_the_callback_says_so() {
        let stand = Stand::new();
        stand.refuses_callback.set(true);
        assert!(!on_recreated(&stand, |_visual| {}));
    }

    #[test]
    fn the_handle_is_taken_as_an_iunknown_and_as_nothing_else() {
        let handle = Stand::new().platform_handle().expect("the stand-in has a handle");
        assert!(visual_of(handle).is_ok(), "the layer's own handle is an IUnknown");
        // The Mac's layer hands out a number (an NSView): not a visual.
        assert!(visual_of(Box::new(0x1000_usize)).is_err());
        assert!(visual_of(Box::new("a visual".to_string())).is_err());
    }
}
