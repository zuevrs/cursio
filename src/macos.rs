//! macOS-only window behaviour: glass behind the whole window.
//!
//! GPUI paints on a clear Metal layer that fills the window's content view,
//! so a view added underneath it shows through wherever GPUI leaves pixels
//! see-through. The glass is that view.

use crate::panel::Shape;
use crate::railplan::{self, PanelPlan, Policy};
use crate::railstatus::PanelFacts;
use crate::sidebar::reveal::LightsSize;
use crate::summon::Frame;
use crate::theme::Appearance;
use gpui_kit::{Window, WindowId};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{msg_send, sel, ClassType as _, MainThreadMarker};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization as _, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSApplicationActivationOptions, NSAutoresizingMaskOptions, NSColor, NSEvent,
    NSGlassEffectView, NSGlassEffectViewStyle, NSPanel, NSRunningApplication, NSScreen, NSStatusBar, NSView,
    NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView,
    NSWindow, NSWindowAnimationBehavior, NSWindowButton, NSWindowCollectionBehavior, NSWindowOrderingMode, NSWindowSharingType,
    NSWindowStyleMask, NSWindowTitleVisibility, NSWorkspace,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;

/// Whether a window may be put where the system would not have it, partly
/// under the menu bar or all of it above the screen. Only while one slides in
/// or out of sight.
static SLIDING: AtomicBool = AtomicBool::new(false);

/// The window's answer to where it may be: while it slides, wherever it is
/// put; otherwise what AppKit's own answer is.
///
/// AppKit keeps the title bar of a window below the menu bar, whatever frame
/// it is given, and a window that cannot leave through the top cannot slide
/// out of the screen.
unsafe extern "C-unwind" fn constrain_frame(
    this: &AnyObject,
    _: Sel,
    frame: NSRect,
    screen: *mut AnyObject,
) -> NSRect {
    if SLIDING.load(Ordering::Relaxed) {
        return frame;
    }
    // SAFETY: the message AppKit's own window class answers, to the same
    // object, with what it was given.
    unsafe { msg_send![super(this, NSWindow::class()), constrainFrameRect: frame, toScreen: screen] }
}

/// Teaches the class of the window to let it slide out of the screen when it
/// is told to (see `sliding`). Done once; a window of another class is left as
/// it is.
fn allow_sliding(window: &NSWindow) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: the window is live; the replacement has the signature of
        // the method it takes the place of (a rectangle and a screen in, a
        // rectangle out), and the encoding says so.
        unsafe {
            let class = objc2::ffi::object_getClass((window as *const NSWindow).cast::<AnyObject>());
            if class.is_null() {
                return;
            }
            let replacement: unsafe extern "C-unwind" fn(&AnyObject, Sel, NSRect, *mut AnyObject) -> NSRect =
                constrain_frame;
            let imp: Imp = std::mem::transmute(replacement);
            objc2::ffi::class_replaceMethod(
                class.cast_mut(),
                sel!(constrainFrameRect:toScreen:),
                imp,
                c"{CGRect={CGPoint=dd}{CGSize=dd}}56@0:8{CGRect={CGPoint=dd}{CGSize=dd}}16@48".as_ptr(),
            );
        }
    });
}

/// Lets windows be put anywhere, above the menu bar and off the screen, while
/// one slides in or out of sight; `false` gives the system its say again.
pub fn sliding(on: bool) {
    SLIDING.store(on, Ordering::Relaxed);
}

/// The glass view of a window, with GPUI's name for the window that made it, which is how it is found again when the window closes (the window number is the system's and is gone with the window).
struct Glassed<V> {
    window: WindowId,
    view: V,
}

thread_local! {
    /// The glass view of each window, by window number.
    static GLASS: RefCell<HashMap<isize, Glassed<Retained<NSView>>>> = RefCell::new(HashMap::new());
}

fn ns_window(window: &Window) -> Option<Retained<NSWindow>> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return None;
    };
    // SAFETY: GPUI's handle points at the window's live NSView, and this runs
    // on the main thread.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    view.window()
}

pub fn window_number(window: &Window) -> Option<u32> {
    ns_window(window).map(|window| window.windowNumber() as u32)
}

/// How the colours of the window are matched to the screen (`display_p3` of the config). GPUI leaves the colour space of the window's layer unset, so the system does no matching
/// and the numbers are shown in the screen's own gamut, which on a Mac is the wide Display P3: that is `on`, and what the window has always had, so it takes the space away again
/// (nil is the layer's own word for none). `off` tags the layer sRGB, and the system matches the colours as it matches a web page's. Whether the layer was found and told is the answer;
/// a window that has no layer yet (or none of the Mac's) is left as it is.
pub fn set_display_p3(window: &Window, on: bool) -> bool {
    use core_graphics::color_space::{kCGColorSpaceSRGB, CGColorSpace, CGColorSpaceRef};
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return false;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return false;
    };
    // SAFETY: GPUI's handle points at the window's live NSView, and this runs on the main thread.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    // SAFETY: `layer` is an `NSView` method that returns the `CAMetalLayer` that GPUI put there (or nothing); `setColorspace:` takes a `CGColorSpaceRef`, or null for none, and
    // the layer keeps its own reference to a space it is given, so the one made here may be let go of when the call returns (the way GPUI itself sets Display P3).
    unsafe {
        let layer: Option<Retained<AnyObject>> = msg_send![view, layer];
        let Some(layer) = layer else {
            return false;
        };
        let srgb = if on { None } else { CGColorSpace::create_with_name(kCGColorSpaceSRGB) };
        let space: *const std::ffi::c_void = match &srgb {
            Some(space) => (&**space as *const CGColorSpaceRef).cast(),
            None => std::ptr::null(),
        };
        let _: () = msg_send![&*layer, setColorspace: space];
    }
    true
}

/// How clear the window's own three buttons (close, minimise, zoom) are, from 0 to 1 (`workspace/chrome_pill.rs`: with the list away and the buttons asked to show
/// only under the pointer, they come and go with the pill). At 0 they are hidden and take no press; GPUI has no call for this (it moves them, `Window::set_traffic_light_position`,
/// and that is all), so it is the system's own: each button is a view of the window, and a view has an alpha and can be hidden.
pub fn set_lights_alpha(window: &Window, alpha: f32) {
    let Some(ns_window) = ns_window(window) else {
        return;
    };
    let alpha = alpha.clamp(0.0, 1.0);
    for kind in [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton] {
        if let Some(button) = ns_window.standardWindowButton(kind) {
            button.setAlphaValue(f64::from(alpha));
            button.setHidden(alpha <= 0.0);
        }
    }
}

/// How big the system draws the window's own three buttons: the width and the height of the first one's frame and how far its left edge is from the second's, in real points (`LightsSize`).
/// The numbers are the buttons' own frames, which GPUI's `Window::set_traffic_light_position` keeps (it moves them and never resizes or respaces them), so they are the same before and after the
/// window puts them where it wants. None where the window cannot say (it has no native window, or no such button), and for a frame that has no size yet, which must not shrink what is made for it
/// to nothing.
pub fn lights_size(window: &Window) -> Option<LightsSize> {
    let ns_window = ns_window(window)?;
    let first = ns_window.standardWindowButton(NSWindowButton::CloseButton)?.frame();
    let second = ns_window.standardWindowButton(NSWindowButton::MiniaturizeButton)?.frame();
    let (diameter, height, pitch) = (first.size.width as f32, first.size.height as f32, (second.origin.x - first.origin.x) as f32);
    (diameter > 0.0 && height > 0.0 && pitch > 0.0).then_some(LightsSize { diameter, height, pitch })
}

/// Asks AppKit to draw the window's view again, so that a window that is shown and whose display link was left stopped draws again (b945,
/// `frame_watch`). It is what GPUI's own `activate` does for a window that is not visible: AppKit calls the view's `displayLayer:`, which
/// stops the link, draws one frame and starts the link again. Only the window's own view is asked; nothing is drawn by this call.
pub fn nudge_frames(window: &Window) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: GPUI's handle points at the window's live NSView, and this runs on the main thread.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    view.setNeedsDisplay(true);
}

/// What the glass of the rail's windows is tinted with: those follow the family, light or dark, and not the look.
fn family_tint(appearance: Appearance) -> [f32; 4] {
    match appearance {
        Appearance::Light => [1.0, 1.0, 1.0, crate::glass_style::TINT_LIGHT],
        Appearance::Dark => [0.03, 0.03, 0.06, crate::glass_style::TINT_DARK],
    }
}

/// What the glass is tinted with: the theme's `tint`, as red, green, blue and alpha.
fn glass_tint(tint: [f32; 4]) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(
        f64::from(tint[0]),
        f64::from(tint[1]),
        f64::from(tint[2]),
        f64::from(tint[3]),
    )
}

/// Whether the window's glass is the system's liquid glass, which lays the tint of the window over its blur itself: the class is in the system from macOS 26, and `CURSIO_GLASS=vibrancy` asks for the older blur,
/// which has none. The glass of the window and of the rail's panels is made by this one question, and so is the hold of the look (`glass_style::Platform::here`), so the numbers that are held for a tint are held
/// only where a tint is drawn.
pub fn liquid_glass() -> bool {
    AnyClass::get(c"NSGlassEffectView").is_some() && std::env::var("CURSIO_GLASS").as_deref() != Ok("vibrancy")
}

/// The view as the glass of macOS 26, when it is one. That class is not in the system before 26: the panels then have a blur, and
/// asking whether a view is of the class by its type would panic in objc2 (inside a callback of AppKit, which aborts the app),
/// so the system is asked for the class first.
fn glass_view(view: &NSView) -> Option<&NSGlassEffectView> {
    AnyClass::get(c"NSGlassEffectView")?;
    view.downcast_ref::<NSGlassEffectView>()
}

fn apply_appearance(window: &NSWindow, appearance: Appearance) {
    // SAFETY: constants AppKit initialises before any window exists.
    let name = unsafe {
        match appearance {
            Appearance::Light => NSAppearanceNameAqua,
            Appearance::Dark => NSAppearanceNameDarkAqua,
        }
    };
    window.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
}

/// Puts glass behind everything GPUI paints and gives the window the
/// appearance that goes with the theme.
pub fn prepare_window(window: &Window, appearance: Appearance, tint: [f32; 4]) {
    let Some(ns_window) = ns_window(window) else {
        return;
    };
    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    let Some(content) = ns_window.contentView() else {
        return;
    };
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: as above.
    let gpui_view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };

    apply_appearance(&ns_window, appearance);
    ns_window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    allow_sliding(&ns_window);
    if std::env::var_os("CURSIO_TOPMOST").is_some() {
        // For screenshots: stay above the backdrop window they are taken against.
        ns_window.setLevel(25);
    }

    let frame = NSRect::new(NSPoint::new(0.0, 0.0), content.bounds().size);
    let glass: Retained<NSView> = if liquid_glass() {
        let glass = NSGlassEffectView::initWithFrame(main_thread.alloc(), frame);
        glass.setStyle(NSGlassEffectViewStyle::Regular);
        glass.setTintColor(Some(&glass_tint(tint)));
        Retained::into_super(glass)
    } else {
        let blur = NSVisualEffectView::initWithFrame(main_thread.alloc(), frame);
        blur.setMaterial(NSVisualEffectMaterial::UnderWindowBackground);
        blur.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        blur.setState(NSVisualEffectState::Active);
        Retained::into_super(blur)
    };
    glass.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    content.addSubview_positioned_relativeTo(&glass, NSWindowOrderingMode::Below, Some(gpui_view));

    GLASS.with(|glasses| {
        glasses
            .borrow_mut()
            .insert(ns_window.windowNumber(), Glassed { window: window.window_handle().window_id(), view: glass });
    });
}

/// Switches the window, and its glass tint, to another look.
pub fn set_appearance(window: &Window, appearance: Appearance, tint: [f32; 4]) {
    let Some(ns_window) = ns_window(window) else {
        return;
    };
    apply_appearance(&ns_window, appearance);
    GLASS.with(|glasses| {
        if let Some(glass) = glasses.borrow().get(&ns_window.windowNumber())
            && let Some(liquid) = glass_view(&glass.view) {
                liquid.setTintColor(Some(&glass_tint(tint)));
            }
    });
}

fn frame_of(rect: NSRect) -> Frame {
    Frame {
        x: rect.origin.x,
        y: rect.origin.y,
        w: rect.size.width,
        h: rect.size.height,
    }
}

/// Which Spaces the window may be on.
///
/// Ordinarily it comes to the Space that is in front, and may sit next to an
/// app that has the whole screen. That is believed to be as far as the system
/// lets an app with a Dock icon go: such a window is believed never to be
/// shown over another app's full screen (Apple's documentation does not say
/// so; `cursio rail status` says what the system has of the rail). An app
/// without a Dock icon (see `Shell::set_over_fullscreen`) may, if its window
/// is on every Space; it is shown wherever the user is, and gone everywhere
/// when it is hidden.
pub fn set_spaces(window: &Window, over_fullscreen: bool) {
    if let Some(ns_window) = ns_window(window) {
        ns_window.setCollectionBehavior(if over_fullscreen {
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
        } else {
            NSWindowCollectionBehavior::MoveToActiveSpace
                | NSWindowCollectionBehavior::FullScreenAuxiliary
        });
    }
}

/// Where the window is, in the system's coordinates.
pub fn frame(window: &Window) -> Option<Frame> {
    ns_window(window).map(|window| frame_of(window.frame()))
}

/// The system's window itself, to be moved with [`place`] and [`fade`] from
/// between two updates of the app. Moving a window makes the system tell GPUI
/// of it on the spot; GPUI cannot take that in while the app is in the middle
/// of an update, and the news would be lost: its idea of where the window is,
/// and of which screen it is on, would be out of date.
pub fn native(window: &Window) -> Option<Retained<NSWindow>> {
    ns_window(window)
}

pub fn place(native: &NSWindow, frame: Frame, display: bool) {
    let rect = NSRect::new(
        NSPoint::new(frame.x, frame.y),
        NSSize::new(frame.w, frame.h),
    );
    native.setFrame_display(rect, display);
    trace_frame(&frame, native.frame());
}

/// For looking at a slide: with `CURSIO_TRACE_SLIDE=/a/file`, each frame the
/// window is given is noted there, with the milliseconds since the first one
/// and what the system made of it.
fn trace_frame(asked: &Frame, got: NSRect) {
    use std::io::Write as _;
    static FIRST: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let Some(path) = std::env::var_os("CURSIO_TRACE_SLIDE") else {
        return;
    };
    let at = FIRST.get_or_init(std::time::Instant::now).elapsed().as_millis();
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(
            file,
            "{at} asked y={:.0} h={:.0}  got y={:.0} h={:.0}",
            asked.y, asked.h, got.origin.y, got.size.height
        );
    }
}

thread_local! {
    /// The program that had the keyboard before the window was brought to
    /// the user: where the keyboard goes back to when the window leaves.
    static BEFORE: RefCell<Option<Retained<NSRunningApplication>>> = const { RefCell::new(None) };
}

/// Notes which program has the keyboard now, before the window takes it.
/// This program itself is not worth noting: when it has the keyboard already,
/// what was noted before stays.
pub fn remember_front() {
    let Some(front) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return;
    };
    if front.processIdentifier() != own_pid() {
        BEFORE.with(|before| *before.borrow_mut() = Some(front));
    }
}

fn own_pid() -> i32 {
    i32::try_from(std::process::id()).unwrap_or(-1)
}

/// What System Settings (Accessibility, Display) says now of Increase contrast and of Reduce transparency, in that order. Offscreen
/// builds never ask, so that a picture does not depend on the settings of the Mac it was drawn on (`access::read`).
#[cfg(not(feature = "offscreen"))]
pub fn display_options() -> (bool, bool) {
    let workspace = NSWorkspace::sharedWorkspace();
    (workspace.accessibilityDisplayShouldIncreaseContrast(), workspace.accessibilityDisplayShouldReduceTransparency())
}

/// Takes the window off the screen again if it is on it, and leaves the app
/// and the keyboard as they are. A window ordered in while the app is hidden
/// brings back with it everything that hiding took away.
pub fn keep_away(window: &Window) {
    if let Some(native) = ns_window(window)
        && native.isVisible()
    {
        native.orderOut(None);
    }
}

/// Takes the window off the screen without hiding the app, which would take
/// the rail's windows too, and gives the keyboard back to the program that
/// had it before the window came. Says whether it could.
pub fn step_aside(window: &Window) -> bool {
    let Some(native) = ns_window(window) else {
        return false;
    };
    native.orderOut(None);
    give_back();
    true
}

/// Shows the system's About panel: the icon, the name and the version of the
/// bundle, which it reads from the bundle itself.
pub fn show_about() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: both are `NSApplication`'s own methods and take what is given:
    // a flag, and the object that asked for it (none).
    unsafe {
        let _: () = msg_send![&*app, activateIgnoringOtherApps: Bool::YES];
        let _: () = msg_send![&*app, orderFrontStandardAboutPanel: std::ptr::null::<AnyObject>()];
    }
}

/// Hands an address to the system as GPUI's own `open_url` does (`NSURL URLWithString:`, then `NSWorkspace openURL:`) and says what the system answered: false for a string that is no URL and for one
/// that no program took. GPUI's call answers nothing, so a press on a link that the system would not open was answered with nothing (b3397, `links::open_told`). The two are raw messages: the
/// `NSURL` class is not among the features that this crate builds `objc2-foundation` with. A window that is drawn for a test or a picture never asks (`links::asks_the_system` says no and
/// `links::open_told` goes the way of `open`), but the function is compiled and called there too, so that the builds that check the code see it and no `allow(dead_code)` is needed.
pub fn open_address(address: &str) -> bool {
    // `class!` and not a lookup by a C string: the name of an Apple class is no text of the window, and the lint of the words counts a lookup of that kind (`words_test`, b2608).
    let url_class = objc2::class!(NSURL);
    let string = NSString::from_str(address);
    // SAFETY: `URLWithString:` is a class method of `NSURL` that takes an `NSString` and answers an `NSURL`, or nil for a string that is none.
    let url: Option<Retained<AnyObject>> = unsafe { msg_send![url_class, URLWithString: &*string] };
    let Some(url) = url else { return false };
    // SAFETY: `openURL:` is a method of `NSWorkspace` that takes an `NSURL` and answers whether the system opened it.
    let opened: Bool = unsafe { msg_send![&*NSWorkspace::sharedWorkspace(), openURL: &*url] };
    opened.as_bool()
}

/// Gives the keyboard back to the program that had it before this app took
/// it, if this app has it still: when the user went elsewhere on their own,
/// there is nothing to give back.
pub fn give_back() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    if !app.isActive() {
        return;
    }
    let before = BEFORE.with(|before| before.borrow_mut().take());
    let handed = before.is_some_and(|before| {
        !before.isTerminated()
            && before.processIdentifier() != own_pid()
            && before.activateWithOptions(NSApplicationActivationOptions::empty())
    });
    if handed {
        return;
    }
    // No one is known to give it to, and the system does not take it back by
    // itself when asked politely. Hiding the app makes it pick the program
    // the user was in before, as ⌘H does, and what hiding took away, the
    // rail's windows, comes back a moment later without the keyboard
    // coming with it.
    app.hide(None);
    // SAFETY: `performSelector:withObject:afterDelay:` is `NSObject`'s, and
    // `unhideWithoutActivation` takes nothing and returns nothing.
    unsafe {
        let _: () = msg_send![
            &*app,
            performSelector: sel!(unhideWithoutActivation),
            withObject: std::ptr::null::<AnyObject>(),
            afterDelay: 0.08f64
        ];
    }
}

/// How see-through the whole window is: 0 for not at all there.
pub fn set_alpha(window: &Window, alpha: f64) {
    if let Some(ns_window) = ns_window(window) {
        fade(&ns_window, alpha);
    }
}

pub fn fade(native: &NSWindow, alpha: f64) {
    native.setAlphaValue(alpha);
}

/// Where the pointer is, in the system's coordinates. Any program may ask:
/// where it is is not what it is doing there.
pub fn pointer() -> Option<(f64, f64)> {
    MainThreadMarker::new()?;
    let at = NSEvent::mouseLocation();
    Some((at.x, at.y))
}

/// Whether the left button of the mouse is held down. Any program may ask,
/// as of where the pointer is.
pub fn left_button_down() -> bool {
    NSEvent::pressedMouseButtons() & 1 != 0
}

/// The part of the screen with the pointer that windows may take: not under
/// the menu bar, and not under the Dock; and where that screen ends at the
/// top, which a window that is out of sight has to be above.
pub fn usable_area_at_pointer() -> Option<(Frame, f64)> {
    let mtm = MainThreadMarker::new()?;
    let pointer = NSEvent::mouseLocation();
    let screens = NSScreen::screens(mtm);
    let under_pointer = screens.iter().find(|screen| {
        let area = screen.frame();
        pointer.x >= area.origin.x
            && pointer.x < area.origin.x + area.size.width
            && pointer.y >= area.origin.y
            && pointer.y < area.origin.y + area.size.height
    });
    let screen = under_pointer.or_else(|| NSScreen::mainScreen(mtm))?;
    let whole = screen.frame();
    Some((frame_of(screen.visibleFrame()), whole.origin.y + whole.size.height))
}

/// The whole of the screen with the pointer, the menu bar and the Dock
/// included, and how tall the main screen is, which is what a window's place
/// is counted from.
pub fn screen_at_pointer() -> Option<(Frame, f64)> {
    let mtm = MainThreadMarker::new()?;
    let pointer = NSEvent::mouseLocation();
    let screens = NSScreen::screens(mtm);
    // The first of the screens is the one with the menu bar.
    let main = screens.iter().next().or_else(|| NSScreen::mainScreen(mtm))?;
    let main_height = main.frame().size.height;
    let under_pointer = screens.iter().find(|screen| {
        let area = screen.frame();
        pointer.x >= area.origin.x
            && pointer.x < area.origin.x + area.size.width
            && pointer.y >= area.origin.y
            && pointer.y < area.origin.y + area.size.height
    });
    let screen = under_pointer.unwrap_or(main);
    Some((frame_of(screen.frame()), main_height))
}

/// What the system says of the top of the screen that `window` fills, for the one question a window in full screen has of it: how far down the menu bar comes over the window when the
/// pointer brings it (`workspace::fullscreen_host`). The two numbers, in points: how tall the menu bar is at least (the most of what the main menu says its bar is, the status bar's thickness and,
/// on a screen with a notch, the notch's own height, which the safe area gives), and how far below the screen's top edge the window begins (a screen with a notch lays a full-screen window below it,
/// and the menu bar comes in that room).
/// `None` for a window that has no AppKit window or screen yet.
pub fn menu_bar_facts(window: &Window) -> Option<(f32, f32)> {
    let ns_window = ns_window(window)?;
    let screen = ns_window.screen()?;
    let (whole, placed) = (screen.frame(), ns_window.frame());
    let below_top = (whole.origin.y + whole.size.height) - (placed.origin.y + placed.size.height);
    let menu = MainThreadMarker::new().and_then(|mtm| NSApplication::sharedApplication(mtm).mainMenu()).map_or(0.0, |menu| menu.menuBarHeight());
    let bar = NSStatusBar::systemStatusBar().thickness().max(screen.safeAreaInsets().top).max(menu);
    Some((bar as f32, below_top.max(0.0) as f32))
}

thread_local! {
    /// What the Dock icon was last told to say, so that the same words asked for again, as a number that follows the tabs does at every change
    /// of a tab, are not put on the icon again.
    static BADGE: RefCell<Option<Option<String>>> = const { RefCell::new(None) };
}

/// What the Dock icon says: a count, a mark, or nothing.
pub fn set_badge(label: Option<&str>) {
    if let Some(mtm) = MainThreadMarker::new() {
        let same = BADGE.with(|held| {
            let mut held = held.borrow_mut();
            let same = held.as_ref().is_some_and(|last| last.as_deref() == label);
            if !same {
                *held = Some(label.map(str::to_string));
            }
            same
        });
        if same {
            return;
        }
        let tile = NSApplication::sharedApplication(mtm).dockTile();
        tile.setBadgeLabel(label.map(NSString::from_str).as_deref());
    }
}

// ---- the rail's panels -------------------------------------------------------

thread_local! {
    /// The glass views of each panel, by window number, in the order of the
    /// shapes they were made for.
    static PANELS: RefCell<HashMap<isize, Vec<Retained<NSView>>>> = RefCell::new(HashMap::new());
}

/// The frame of a shape in the window's content view, which AppKit measures
/// from the bottom left corner where GPUI measures from the top left.
fn shape_frame(shape: &Shape, content_height: f64) -> NSRect {
    NSRect::new(
        NSPoint::new(shape.x, content_height - shape.y - shape.h),
        NSSize::new(shape.w, shape.h),
    )
}

fn set_radius(view: &NSView, radius: f64) {
    if let Some(liquid) = glass_view(view) {
        liquid.setCornerRadius(radius);
        return;
    }
    // SAFETY: `layer` is an `NSView` method that returns a `CALayer` (or
    // nothing); `cornerRadius` and `masksToBounds` are its properties.
    unsafe {
        let layer: Option<Retained<AnyObject>> = msg_send![view, layer];
        if let Some(layer) = layer {
            let _: () = msg_send![&*layer, setCornerRadius: radius];
            let _: () = msg_send![&*layer, setMasksToBounds: Bool::YES];
        }
    }
}

/// Whether the rail's panels are on every Space (`rail_everywhere` of the config). A panel's flags are set as it opens,
/// in `prepare_panel_with`, which has no one to ask, so the shell tells it here, before the first panel and at every change
/// of the config. On by default: the rail has always asked for it.
static RAIL_EVERYWHERE: AtomicBool = AtomicBool::new(true);

pub fn set_rail_everywhere(on: bool) {
    RAIL_EVERYWHERE.store(on, Ordering::Relaxed);
}

/// The kind of app Cursio is now, as the system has it: with a Dock icon, or without.
pub fn policy() -> Option<Policy> {
    let mtm = MainThreadMarker::new()?;
    Policy::from_number(NSApplication::sharedApplication(mtm).activationPolicy().0 as i64)
}

/// What the rail's panels are to ask of the system now.
pub fn rail_plan() -> PanelPlan {
    railplan::panel_plan(policy().unwrap_or(Policy::Regular), RAIL_EVERYWHERE.load(Ordering::Relaxed))
}

/// Hands a panel what `railplan` says it is to ask: how high it sits, which Spaces it is on, and that it neither goes
/// when Cursio is not in front nor when Cursio is hidden. A floating panel is set first, because the system moves the
/// level with it; the level that is asked for is then the last word.
pub fn apply_plan(panel: &NSWindow, plan: &PanelPlan) {
    if let Some(floating) = panel.downcast_ref::<NSPanel>() {
        floating.setFloatingPanel(plan.floating);
    }
    panel.setLevel(plan.level as isize);
    panel.setHidesOnDeactivate(plan.hides_on_deactivate);
    panel.setCanHide(plan.can_hide);
    panel.setCollectionBehavior(NSWindowCollectionBehavior(plan.behaviour as usize));
}

/// What the system has of a panel, for `cursio rail status`.
pub fn panel_facts(native: &NSWindow, which: &str) -> PanelFacts {
    let frame = native.frame();
    let panel = native.downcast_ref::<NSPanel>();
    PanelFacts {
        which: which.to_string(),
        class: native.class().name().to_string_lossy().into_owned(),
        is_panel: panel.is_some(),
        level: native.level() as i64,
        behaviour: native.collectionBehavior().0 as u64,
        floating: panel.is_some_and(|panel| panel.isFloatingPanel()),
        hides_on_deactivate: native.hidesOnDeactivate(),
        can_hide: native.canHide(),
        visible: native.isVisible(),
        on_active_space: native.isOnActiveSpace(),
        frame: [frame.origin.x, frame.origin.y, frame.size.width, frame.size.height],
        screen: native.screen().map(|screen| screen.localizedName().to_string()),
    }
}

/// Keep the GPUI view for native panel setup between app updates. The window can go away
/// before setup, so its live view is obtained only after the window handle was checked.
pub fn panel_view(window: &Window) -> Option<Retained<NSView>> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return None };
    // SAFETY: GPUI's handle points at the live NSView of this window. This runs on the main thread.
    unsafe { Retained::retain(handle.ns_view.cast::<NSView>().as_ptr()) }
}

/// Dress the panel without changing its keyboard target. The rail and the quick terminal
/// use different plans for where they sit and when they are visible.
pub fn prepare_panel_with(gpui_view: &NSView, shapes: &[Shape], appearance: Appearance, plan: &PanelPlan) {
    let Some(panel) = gpui_view.window() else { return };
    let Some(main_thread) = MainThreadMarker::new() else { return };
    let Some(content) = panel.contentView() else { return };

    style_panel(&panel, appearance, plan);

    let height = content.bounds().size.height;
    let mut views = Vec::new();
    for shape in shapes {
        let frame = shape_frame(shape, height);
        let backdrop: Retained<NSView> = if liquid_glass() {
            let glass = NSGlassEffectView::initWithFrame(main_thread.alloc(), frame);
            glass.setStyle(NSGlassEffectViewStyle::Regular);
            glass.setTintColor(Some(&glass_tint(family_tint(appearance))));
            Retained::into_super(glass)
        } else {
            let blur = NSVisualEffectView::initWithFrame(main_thread.alloc(), frame);
            blur.setMaterial(NSVisualEffectMaterial::HUDWindow);
            blur.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
            blur.setState(NSVisualEffectState::Active);
            blur.setWantsLayer(true);
            Retained::into_super(blur)
        };
        set_radius(&backdrop, shape.radius);
        content.addSubview_positioned_relativeTo(&backdrop, NSWindowOrderingMode::Below, Some(gpui_view));
        views.push(backdrop);
    }
    PANELS.with(|panels| {
        panels.borrow_mut().insert(panel.windowNumber(), views);
    });
    // Changing the style took the keyboard from GPUI's view, which is what
    // typing goes through: it is given back.
    panel.makeFirstResponder(Some(gpui_view));
}

fn style_panel(panel: &NSWindow, appearance: Appearance, plan: &PanelPlan) {
    panel.setHasShadow(false);
    // GPUI makes a window without a title bar a titled one with the title
    // hidden, and the system still draws the hairline along its top edge.
    panel.setStyleMask(NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel);
    // How high it sits, which Spaces it is on and that it stays when another app is in front: `railplan` says, from
    // `rail_everywhere` and from the kind of app Cursio is. It is given after the style, which would undo some of it.
    apply_plan(panel, plan);
    apply_appearance(panel, appearance);
}

/// Share panels have no glass. A style change can resize the GPUI view synchronously, so
/// this runs between app updates. Keep the panel's own responder without activating it.
pub fn finish_share_panel(panel: &NSWindow, appearance: Appearance, frame: Frame, through: bool) {
    let responder = panel.firstResponder();
    // A floating utility window can cover the only place to review or stop a step.
    // Use the rail's status level for the controls. Keep the pass-through marks underneath.
    let mut plan = quick_plan();
    if !through {
        plan.level = railplan::LEVEL;
    }
    style_panel(panel, appearance, &plan);
    panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
    set_sharing(panel, true);
    if let Some(responder) = responder {
        panel.makeFirstResponder(Some(&responder));
    }
    reshape_panel(panel, frame, &[]);
}

/// Puts a panel in a frame, with its glass in the shapes given: the same
/// number as it was made with.
pub fn reshape_panel(native: &NSWindow, frame: Frame, shapes: &[Shape]) {
    let rect = NSRect::new(NSPoint::new(frame.x, frame.y), NSSize::new(frame.w, frame.h));
    native.setFrame_display(rect, true);
    let height = native.contentView().map_or(frame.h, |content| content.bounds().size.height);
    PANELS.with(|panels| {
        if let Some(views) = panels.borrow().get(&native.windowNumber()) {
            for (view, shape) in views.iter().zip(shapes) {
                view.setFrame(shape_frame(shape, height));
                set_radius(view, shape.radius);
            }
        }
    });
}

/// Gives a panel's glass the tint for the other appearance.
pub fn retint_panel(native: &NSWindow, appearance: Appearance) {
    apply_appearance(native, appearance);
    PANELS.with(|panels| {
        if let Some(views) = panels.borrow().get(&native.windowNumber()) {
            for view in views {
                if let Some(liquid) = glass_view(view) {
                    liquid.setTintColor(Some(&glass_tint(family_tint(appearance))));
                }
            }
        }
    });
}

/// A panel that is closed has no glass to keep.
pub fn forget_panel(native: &NSWindow) {
    PANELS.with(|panels| {
        panels.borrow_mut().remove(&native.windowNumber());
    });
}

/// What the quick terminal's panel is to ask of the system now (`railplan::quick_plan`).
pub fn quick_plan() -> PanelPlan {
    railplan::quick_plan(policy().unwrap_or(Policy::Regular))
}

/// A panel of the quick terminal: the rail's panels' family (`prepare_panel_with`: no title bar, no shadow of the system's own, glass behind its shapes) with the plan of its own, no
/// animation as it comes or goes, and, while `out_of_sharing` is on, left out of what the system shares of the screen.
pub fn prepare_quick_panel(window: &Window, shapes: &[Shape], appearance: Appearance, out_of_sharing: bool) {
    if let Some(view) = panel_view(window) {
        prepare_panel_with(&view, shapes, appearance, &quick_plan());
    }
    if let Some(panel) = ns_window(window) {
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        set_sharing(&panel, out_of_sharing);
    }
}

/// Leaves a window out of what the system shares of the screen (a screen share, a recording, a screenshot: `sharingType` none), or puts it back in.
pub fn set_sharing(native: &NSWindow, out_of_sharing: bool) {
    native.setSharingType(if out_of_sharing { NSWindowSharingType::None } else { NSWindowSharingType::ReadOnly });
}

/// Lets every press and every move of the pointer go through a window to what is under it, or takes them again.
pub fn click_through(native: &NSWindow, through: bool) {
    native.setIgnoresMouseEvents(through);
}

/// Where a window is now, in the system's coordinates.
pub fn native_frame(native: &NSWindow) -> Frame {
    frame_of(native.frame())
}

/// Every display, as the quick terminal chooses among them: the one with the menu bar first, each with all of it and the part that windows may take.
pub fn displays() -> Vec<crate::quick_terminal::Display> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Vec::new();
    };
    NSScreen::screens(mtm)
        .iter()
        .map(|screen| crate::quick_terminal::Display {
            name: screen.localizedName().to_string(),
            whole: frame_of(screen.frame()),
            free: frame_of(screen.visibleFrame()),
        })
        .collect()
}

/// Where the top window of the app in front is, in the system's coordinates (up is higher), or none: Cursio itself is in front, or the app has no window on the screen.
/// The system lists windows from the corner of the main display with down as higher, so it is turned over by the main display's height.
pub fn front_window_frame() -> Option<Frame> {
    let front = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let pid = front.processIdentifier();
    if pid == own_pid() {
        return None;
    }
    let mtm = MainThreadMarker::new()?;
    let main_height = NSScreen::screens(mtm).iter().next()?.frame().size.height;
    let listed = crate::screen::windows_on_screen().ok()?;
    let window = listed.iter().find(|window| window.pid == pid && window.layer == 0 && window.alpha > 0.05 && window.width >= 4.0 && window.height >= 4.0)?;
    Some(Frame { x: window.x, y: main_height - window.y - window.height, w: window.width, h: window.height })
}

/// The main screen's free part (not under the menu bar nor the Dock), and
/// where that screen ends at the top.
pub fn primary_area() -> Option<(Frame, f64)> {
    let mtm = MainThreadMarker::new()?;
    // The first of the screens is the one with the menu bar.
    let screens = NSScreen::screens(mtm);
    let screen = screens.iter().next().or_else(|| NSScreen::mainScreen(mtm))?;
    let whole = screen.frame();
    Some((frame_of(screen.visibleFrame()), whole.origin.y + whole.size.height))
}

/// `NSInformationalRequest` in AppKit's `NSRequestUserAttentionType`: a single bounce of the Dock icon.
#[cfg(not(feature = "offscreen"))]
const NS_INFORMATIONAL_REQUEST: usize = 10;

/// Asks the Dock icon to bounce once (`NSInformationalRequest`) while Cursio is in the background.
///
/// Offscreen builds and tests never bounce the real Dock icon.
#[cfg(not(feature = "offscreen"))]
pub fn request_user_attention_once() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    if app.isActive() {
        return;
    }
    // SAFETY: `requestUserAttention:` takes `NSRequestUserAttentionType` (`NSUInteger`) and returns an `NSInteger` request id.
    let _: isize = unsafe { msg_send![&app, requestUserAttention: NS_INFORMATIONAL_REQUEST] };
}

#[cfg(feature = "offscreen")]
pub fn request_user_attention_once() {}

/// The sounds that are playing or have just played: a sound that is let go of the moment it starts is cut short, so the last few are held
/// until the next ones push them out (each is a few kilobytes and a third of a second long).
#[cfg(not(feature = "offscreen"))]
const SOUNDS_HELD: usize = 4;

#[cfg(not(feature = "offscreen"))]
std::thread_local! {
    static SOUNDS: RefCell<std::collections::VecDeque<Retained<AnyObject>>> = const { RefCell::new(std::collections::VecDeque::new()) };
}

/// Plays a short sound given as the bytes of a WAV file (`notify::tone`), with the system's own sound service (`NSSound`: no framework to link
/// and no crate, the class is in AppKit). It does nothing when the class or the sound is not there, and never waits for the sound to end.
/// Offscreen builds, which scripts run, have no speaker to reach and never play: a script reads the record of the tones instead.
#[cfg(not(feature = "offscreen"))]
pub fn play_tone(wav: &[u8]) {
    if MainThreadMarker::new().is_none() || wav.is_empty() {
        return;
    }
    let (Some(data_class), Some(sound_class)) = (AnyClass::get(c"NSData"), AnyClass::get(c"NSSound")) else {
        return;
    };
    // SAFETY: `+[NSData dataWithBytes:length:]` copies the bytes, so the slice is not kept; `-[NSSound initWithData:]` returns a retained sound
    // or nil, `-[NSSound play]` returns a BOOL and is called from the main thread, as AppKit wants. The sound is kept in `SOUNDS` while it plays.
    unsafe {
        let data: *mut AnyObject = msg_send![data_class, dataWithBytes: wav.as_ptr().cast::<std::ffi::c_void>(), length: wav.len()];
        if data.is_null() {
            return;
        }
        let blank: objc2::rc::Allocated<AnyObject> = msg_send![sound_class, alloc];
        let sound: Option<Retained<AnyObject>> = msg_send![blank, initWithData: data];
        let Some(sound) = sound else {
            return;
        };
        let _: Bool = msg_send![&*sound, play];
        SOUNDS.with(|held| {
            let mut held = held.borrow_mut();
            held.push_back(sound);
            while held.len() > SOUNDS_HELD {
                held.pop_front();
            }
        });
    }
}

#[cfg(feature = "offscreen")]
pub fn play_tone(_wav: &[u8]) {}

// `INFocusStatusCenter` is in the Intents framework, which the program links for it (the class is not in AppKit).
#[cfg(not(feature = "offscreen"))]
#[link(name = "Intents", kind = "framework")]
unsafe extern "C" {}

/// `INFocusStatusAuthorizationStatus`: what the person said to the one question the Mac asks about it (`notDetermined` and `authorized`; `restricted` and
/// `denied` are every other number).
#[cfg(not(feature = "offscreen"))]
const FOCUS_UNDECIDED: isize = 0;
#[cfg(not(feature = "offscreen"))]
const FOCUS_ALLOWED: isize = 3;

/// The question was put to the person once in this run: asking again would only stack the same card up.
#[cfg(not(feature = "offscreen"))]
static FOCUS_ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the Mac is in a Focus (Do Not Disturb, Work, Sleep or one of the person's own), as `INFocusStatusCenter` says it to an app that the person allowed to
/// see it. The first time it is asked, the Mac asks the person (the sentence it shows is `NSFocusStatusUsageDescription` of the bundle's Info.plist) and the answer
/// of that call is no, since it is not known yet. It is `false` too where the person said no and where the program has no bundle to say why it asks (the Mac ends a
/// program that asks without). A scripted run never gets here: the notifier is given no way to this call there (`notify::system_focus_is_on`), and the tone plays as it did
/// before Cursio looked at Focus at all.
#[cfg(not(feature = "offscreen"))]
pub fn focus_is_on() -> bool {
    focus_read(true).unwrap_or(false)
}

/// Whether a Focus of the Mac is on, read without the question that `focus_is_on` puts to the person the first time: it says so only where the person allowed the program to see
/// it already, and says nothing (`None`) where the Mac was never asked, where the person said no and where the program has no bundle to say why it asks. A page of the settings reads it
/// to tell what a switch does now, so that opening a page never raises a card of the system.
#[cfg(not(feature = "offscreen"))]
pub fn focus_status() -> Option<bool> {
    focus_read(false)
}

/// What both of the above read: the Mac's answer, or none where it gives none. `may_ask` is whether the one question of a run may be put to the person here (it is put once).
#[cfg(not(feature = "offscreen"))]
fn focus_read(may_ask: bool) -> Option<bool> {
    MainThreadMarker::new()?;
    let bundle = objc2_foundation::NSBundle::mainBundle();
    let has = |key: &str| bundle.objectForInfoDictionaryKey(&NSString::from_str(key)).is_some();
    if !has("NSFocusStatusUsageDescription") {
        return None;
    }
    // The class is in the Intents framework that the program links for it, and the bundle that says why it asks is the only one that reaches this line.
    let center_class = objc2::class!(INFocusStatusCenter);
    // SAFETY: `+[INFocusStatusCenter defaultCenter]` is the shared center (or nil); `authorizationStatus` is an `NSInteger`; `focusStatus` is an `INFocusStatus` whose
    // `isFocused` is an `NSNumber`, nil where the Mac does not say; `boolValue` is a `BOOL`. The completion handler of the one question is a heap block that the Mac
    // copies for as long as it needs it, and it does nothing: the next question about the status reads the answer.
    unsafe {
        let center: *mut AnyObject = msg_send![center_class, defaultCenter];
        if center.is_null() {
            return None;
        }
        let authorization: isize = msg_send![center, authorizationStatus];
        if authorization == FOCUS_UNDECIDED {
            if may_ask && !FOCUS_ASKED.swap(true, Ordering::Relaxed) {
                let answered = block2::RcBlock::new(|_: isize| {});
                let _: () = msg_send![center, requestAuthorizationWithCompletionHandler: &*answered];
            }
            return None;
        }
        if authorization != FOCUS_ALLOWED {
            return None;
        }
        let status: *mut AnyObject = msg_send![center, focusStatus];
        if status.is_null() {
            return None;
        }
        let focused: *mut AnyObject = msg_send![status, isFocused];
        if focused.is_null() {
            return None;
        }
        let on: Bool = msg_send![focused, boolValue];
        Some(on.as_bool())
    }
}

#[cfg(feature = "offscreen")]
pub fn focus_is_on() -> bool {
    false
}

/// A window that is drawn for a picture has no Focus to ask: a script says what the Mac would in a file `focus` beside the settings file (`on` or `off`), and with nothing said the
/// Mac says nothing. A test never reads it.
#[cfg(feature = "offscreen")]
pub fn focus_status() -> Option<bool> {
    if cfg!(test) {
        return None;
    }
    match std::fs::read_to_string(crate::config::config_path().with_file_name("focus")).ok()?.trim() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// What the system said last of banners for Cursio (`UNAuthorizationStatus`: 0 not asked, 1 refused, 2 allowed, 3 provisional, 4 ephemeral), or -1 before it has answered.
#[cfg(not(feature = "offscreen"))]
static BANNER_STATUS: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(-1);

/// Asks the system what it lets Cursio do about banners and keeps the answer for `banner_status`: the notification center answers on a queue of its own within a few
/// milliseconds, so a reader that asks now gets the answer of the time before. A program that is not in an app bundle is left alone: the center raises an exception there
/// and the process ends (`gpui-pre-macos` guards its own use the same way), so a run from `cargo run` reads nothing. Offscreen builds never ask.
#[cfg(not(feature = "offscreen"))]
pub fn ask_banner_status() {
    // The main bundle has an identifier only inside an app: outside one nothing is asked.
    if objc2_foundation::NSBundle::mainBundle().bundleIdentifier().is_none() {
        return;
    }
    let Some(centers) = AnyClass::get(c"UNUserNotificationCenter") else {
        return;
    };
    // SAFETY: `+[UNUserNotificationCenter currentNotificationCenter]` is the shared center, which answers `-getNotificationSettingsWithCompletionHandler:` with the settings
    // object on an arbitrary queue; `-authorizationStatus` returns an `NSInteger`, and the block only stores it in an atomic.
    unsafe {
        let center: *mut AnyObject = msg_send![centers, currentNotificationCenter];
        if center.is_null() {
            return;
        }
        let answer = block2::RcBlock::new(|settings: *mut AnyObject| {
            if settings.is_null() {
                return;
            }
            // The block is made inside the `unsafe` block above, which covers it: the settings object is the system's, live for the call.
            let status: isize = msg_send![settings, authorizationStatus];
            BANNER_STATUS.store(status, Ordering::Relaxed);
        });
        let _: () = msg_send![center, getNotificationSettingsWithCompletionHandler: &*answer];
    }
}

/// The last answer of the system about banners (see `ask_banner_status`), or none before it has answered.
#[cfg(not(feature = "offscreen"))]
pub fn banner_status() -> Option<isize> {
    let status = BANNER_STATUS.load(Ordering::Relaxed);
    (status >= 0).then_some(status)
}

#[cfg(feature = "offscreen")]
pub fn ask_banner_status() {}

#[cfg(feature = "offscreen")]
pub fn banner_status() -> Option<isize> {
    None
}

// The banner that wears a picture (b3508, `notify::picture`): the half that talks to the system is `macos/banner.rs`, which GPUI's own post of a banner has no way to do (it has no attachment). The build for scripts has no banner of the system
// to post and says no, so that a scripted run keeps the record of the banner that it would have told and hands nothing to the system.
#[cfg(not(feature = "offscreen"))]
mod banner;
#[cfg(not(feature = "offscreen"))]
pub use banner::{post as post_banner, ready as banner_pictures_ready};

#[cfg(feature = "offscreen")]
pub fn banner_pictures_ready() -> bool {
    false
}

#[cfg(feature = "offscreen")]
pub fn post_banner(_: &crate::notify::picture::Request) -> bool {
    false
}

/// A soft tap on the trackpad (`NSHapticFeedbackManager`, the "alignment" pattern: the one a thing that snaps to a place gives), at once. A Mac with no Force Touch
/// trackpad does nothing, as does a call from any thread but the main one. Offscreen builds, which scripts run, have no hand on a trackpad and never tap: a script reads the
/// record of the taps instead (`Shell::rail_taps`).
#[cfg(not(feature = "offscreen"))]
pub fn tap() {
    use objc2_app_kit::{NSHapticFeedbackManager, NSHapticFeedbackPattern, NSHapticFeedbackPerformanceTime, NSHapticFeedbackPerformer as _};
    if MainThreadMarker::new().is_none() {
        return;
    }
    NSHapticFeedbackManager::defaultPerformer()
        .performFeedbackPattern_performanceTime(NSHapticFeedbackPattern::Alignment, NSHapticFeedbackPerformanceTime::Now);
}

#[cfg(feature = "offscreen")]
pub fn tap() {}

#[cfg(not(feature = "offscreen"))]
#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

/// Reads `SMAppService.mainAppService.status` (`0` = not registered, `1` = enabled, `2` = requires approval, `3` = not found).
///
/// Offscreen and scripted runs never query or touch macOS Login Items.
#[cfg(not(feature = "offscreen"))]
pub fn login_item_status_raw() -> isize {
    if std::env::var_os("CURSIO_SCRIPT").is_some() {
        return 0;
    }
    let Some(cls) = AnyClass::get(c"SMAppService") else {
        return 3;
    };
    // SAFETY: `+[SMAppService mainAppService]` returns the shared login-item service for the main bundle, and `-[SMAppService status]`
    // returns `SMAppServiceStatus` (`NSInteger`).
    unsafe {
        let service: *mut AnyObject = msg_send![cls, mainAppService];
        if service.is_null() {
            return 3;
        }
        msg_send![service, status]
    }
}

#[cfg(feature = "offscreen")]
pub fn login_item_status_raw() -> isize {
    0
}

/// Registers or unregisters `SMAppService.mainAppService` as a login item, returning the new raw `SMAppServiceStatus` on success.
///
/// Offscreen and scripted runs never register or unregister a login item on the host machine.
#[cfg(not(feature = "offscreen"))]
pub fn set_login_item_enabled(enable: bool) -> Result<isize, String> {
    if std::env::var_os("CURSIO_SCRIPT").is_some() {
        return Ok(isize::from(enable));
    }
    let Some(cls) = AnyClass::get(c"SMAppService") else {
        return Err(tr!("Available when Cursio is in Applications").to_string());
    };
    // SAFETY: `registerAndReturnError:` and `unregisterAndReturnError:` take an out `NSError **` pointer and return `BOOL`.
    unsafe {
        let service: *mut AnyObject = msg_send![cls, mainAppService];
        if service.is_null() {
            return Err(tr!("Available when Cursio is in Applications").to_string());
        }
        let mut err: *mut AnyObject = std::ptr::null_mut();
        let ok: Bool = if enable {
            msg_send![service, registerAndReturnError: &mut err]
        } else {
            msg_send![service, unregisterAndReturnError: &mut err]
        };
        let status: isize = msg_send![service, status];
        if ok.as_bool() || (enable && status == 2) {
            Ok(status)
        } else {
            Err(tr!("Move Cursio to Applications to open it at login").to_string())
        }
    }
}

#[cfg(feature = "offscreen")]
pub fn set_login_item_enabled(enable: bool) -> Result<isize, String> {
    Ok(isize::from(enable))
}

/// Opens System Settings at General -> Login Items (`+[SMAppService openSystemSettingsLoginItems]`).
#[cfg(not(feature = "offscreen"))]
pub fn open_login_items_settings() {
    if std::env::var_os("CURSIO_SCRIPT").is_some() {
        return;
    }
    let Some(cls) = AnyClass::get(c"SMAppService") else {
        return;
    };
    // SAFETY: `+[SMAppService openSystemSettingsLoginItems]` is a class method taking no arguments and returning void.
    unsafe {
        let _: () = msg_send![cls, openSystemSettingsLoginItems];
    }
}

#[cfg(feature = "offscreen")]
pub fn open_login_items_settings() {}

/// Moves the file or the folder at `path` to the Trash and says in a few words why when it could not (the cause, as `io_words` says it, for a sentence that has the name of the
/// file before it). It is the system's own call, `-[NSFileManager trashItemAtURL:resultingItemURL:error:]`: the thing is where a person looks for it, Put Back knows its place,
/// and it is no removal. (A plain move into `~/.Trash` is refused to a program that the person has not given leave to read that folder.)
///
/// The offscreen build is what the tests and the scripted runs are made with, and a move into a person's own Trash is not one that either could take back, so there it says no.
/// The call below is still compiled there (and not called), so that a mistake in it shows in a test build and not only in the window's.
pub fn trash_item(path: &std::path::Path) -> Result<(), String> {
    if cfg!(feature = "offscreen") {
        return Err(tr!("the Trash is not used in a test").to_string());
    }
    system_trash(path)
}

fn system_trash(path: &std::path::Path) -> Result<(), String> {
    use objc2_foundation::NSError;
    let Some(text) = path.to_str() else {
        return Err(tr!("its name is not text").to_string());
    };
    // The two classes are Foundation's own and are in every program that has a window, so they are named as names (`class!`), not looked up by a string that may come back empty.
    let (files, urls) = (objc2::class!(NSFileManager), objc2::class!(NSURL));
    objc2::rc::autoreleasepool(|_| {
        // SAFETY: `+[NSURL fileURLWithPath:]` is given a string and answers a file URL (or nothing); `+[NSFileManager defaultManager]` is the shared manager, which answers
        // `-trashItemAtURL:resultingItemURL:error:` for that URL, with a place for the new URL that may be NULL and an out `NSError **`, and returns `BOOL`.
        unsafe {
            let url: Option<Retained<AnyObject>> = msg_send![urls, fileURLWithPath: &*NSString::from_str(text)];
            let manager: Option<Retained<AnyObject>> = msg_send![files, defaultManager];
            let (Some(url), Some(manager)) = (url, manager) else {
                return Err(tr!("the system would not make an address of it").to_string());
            };
            let mut error: *mut NSError = std::ptr::null_mut();
            let done: Bool = msg_send![&*manager, trashItemAtURL: &*url, resultingItemURL: std::ptr::null_mut::<*mut AnyObject>(), error: &mut error];
            if done.as_bool() { Ok(()) } else { Err(crate::io_words::why(&trash_error(error.as_ref()))) }
        }
    })
}

/// What a refused move to the Trash was, as an error that `io_words` has words for: the number of the system's own error where it has one, else its own sentence. The domains
/// are the system's constants and not strings written here.
fn trash_error(error: Option<&objc2_foundation::NSError>) -> std::io::Error {
    use objc2_foundation::{NSCocoaErrorDomain, NSPOSIXErrorDomain};
    use std::io::{Error, ErrorKind};
    let Some(error) = error else {
        return Error::other(tr!("the system did not say why"));
    };
    let (code, domain) = (error.code(), error.domain());
    // SAFETY: the two are the system's own constants, which stay for as long as the program does.
    let (cocoa, posix) = unsafe { (&*domain == NSCocoaErrorDomain, &*domain == NSPOSIXErrorDomain) };
    match code {
        // `NSFileNoSuchFileError` and `NSFileReadNoSuchFileError`, `NSFileWriteNoPermissionError` and `NSFileReadNoPermissionError`, `NSFileWriteOutOfSpaceError` (`ENOSPC`)
        // and `NSFileWriteVolumeReadOnlyError` (`EROFS`).
        4 | 260 if cocoa => Error::from(ErrorKind::NotFound),
        257 | 513 if cocoa => Error::from(ErrorKind::PermissionDenied),
        640 if cocoa => Error::from_raw_os_error(28),
        642 if cocoa => Error::from_raw_os_error(30),
        number if posix => Error::from_raw_os_error(i32::try_from(number).unwrap_or(0)),
        // The system's own sentence, cut to a line and written as a cause is (a small first letter, no full stop).
        _ => {
            let said = error.localizedDescription().to_string();
            let said = crate::graphemes::head(said.trim().trim_end_matches('.'), 160);
            let mut letters = said.chars();
            Error::other(letters.next().map_or_else(String::new, |first| first.to_lowercase().chain(letters).collect()))
        }
    }
}

// Carbon's three calls for secure event input (`CarbonEventsCore.h`, in HIToolbox): the ones that Terminal's "Secure Keyboard Entry" uses.
// They are linked, and named, in no test and no scripted build: a test never has the real ones to call (`secure_input::system` gives the
// recording input there).
#[cfg(not(any(test, feature = "offscreen")))]
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn EnableSecureEventInput() -> i32;
    fn DisableSecureEventInput() -> i32;
    fn IsSecureEventInputEnabled() -> u8;
}

/// The system's secure event input: while an ask is out, no other program can read the keys typed into the app in front. The system
/// counts the asks, which is why `secure_input::Keeper` is the one that makes them, and only on a change.
///
/// A scripted run (`CURSIO_SCRIPT`) never asks, even in a binary that has the calls: the keys of a machine that runs a test are not ours.
#[cfg(not(any(test, feature = "offscreen")))]
pub struct SecureEventInput;

#[cfg(not(any(test, feature = "offscreen")))]
impl crate::secure_input::SecureInput for SecureEventInput {
    fn enable(&mut self) {
        if std::env::var_os("CURSIO_SCRIPT").is_some() {
            return;
        }
        // SAFETY: `EnableSecureEventInput` takes no arguments and returns an `OSStatus`; it adds one to the process's count of asks.
        let _ = unsafe { EnableSecureEventInput() };
    }

    fn disable(&mut self) {
        if std::env::var_os("CURSIO_SCRIPT").is_some() {
            return;
        }
        // SAFETY: `DisableSecureEventInput` takes no arguments and returns an `OSStatus`; it takes one off the count, which is only called
        // for an ask that `secure_input::Keeper` made.
        let _ = unsafe { DisableSecureEventInput() };
    }

    fn is_enabled(&self) -> bool {
        if std::env::var_os("CURSIO_SCRIPT").is_some() {
            return false;
        }
        // SAFETY: `IsSecureEventInputEnabled` takes no arguments and returns a `Boolean` (an unsigned byte).
        unsafe { IsSecureEventInputEnabled() != 0 }
    }
}

// ---- the glass under each pane -----------------------------------------------

/// A layer of glass under one pane's card (`pane_glass`): the pane it is for, the card's place in the window in real points from the window's top left corner (the layer's corners are as
/// round as the card's), and how clear it is, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneGlass {
    pub pane: u32,
    pub shape: Shape,
    pub alpha: f32,
}

/// What one window keeps of its layers: the view of each pane with what it was last given, so that a frame that changes nothing asks the system for nothing, and the tint they were made with.
/// `window` is GPUI's name for the window that made them, which is how they are found again when it closes (the window number is the system's and is gone with the window).
struct PaneLayers<V> {
    window: WindowId,
    tint: [f32; 4],
    views: HashMap<u32, (V, PaneGlass)>,
}

thread_local! {
    /// The layers of glass under the panes of each window, by window number.
    static PANE_GLASS: RefCell<HashMap<isize, PaneLayers<Retained<NSView>>>> = RefCell::new(HashMap::new());
}

/// Takes everything that `window` kept in `all` out of it, and the views with it.
fn forget_in<V>(all: &mut HashMap<isize, PaneLayers<V>>, window: WindowId) {
    all.retain(|_, kept| kept.window != window);
}

/// Takes the glass view that `window` kept in `all` out of it, and the view with it.
fn forget_glass_in<V>(all: &mut HashMap<isize, Glassed<V>>, window: WindowId) {
    all.retain(|_, kept| kept.window != window);
}

/// What a window that has closed leaves behind is let go: the glass behind everything GPUI paints (`prepare_window`) and the views of its panes' glass (`place_pane_glass`) that the maps held. The window is
/// no longer there to ask for its number, so they are found by GPUI's name for it.
pub fn forget_glass(window: WindowId) {
    GLASS.with(|all| forget_glass_in(&mut all.borrow_mut(), window));
    PANE_GLASS.with(|all| forget_in(&mut all.borrow_mut(), window));
}

/// Gives each pane in `layers` a glass view of its own, under what GPUI paints and over the window's own glass, and takes away the view of every pane that is not in the list. `tint` is what
/// they are tinted with. Where nothing is asked and nothing is kept, this is one look at a map. The system's liquid glass is the only glass made here: where the system has none, nothing is.
pub fn place_pane_glass(window: &Window, layers: &[PaneGlass], tint: [f32; 4]) {
    let Some(ns_window) = ns_window(window) else {
        return;
    };
    let number = ns_window.windowNumber();
    let kept = PANE_GLASS.with(|all| all.borrow().contains_key(&number));
    if (layers.is_empty() && !kept) || !liquid_glass() {
        return;
    }
    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    let Some(content) = ns_window.contentView() else {
        return;
    };
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: GPUI's handle points at the window's live NSView, and this runs on the main thread, in the frame that draws the window.
    let gpui_view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    let height = content.bounds().size.height;
    let window_id = window.window_handle().window_id();
    PANE_GLASS.with(|all| {
        let mut all = all.borrow_mut();
        // A number that the system has handed to a new window since the one that kept this entry closed: what it kept is not this window's.
        if all.get(&number).is_some_and(|kept| kept.window != window_id) {
            all.remove(&number);
        }
        let kept = all.entry(number).or_insert_with(|| PaneLayers { window: window_id, tint, views: HashMap::new() });
        kept.views.retain(|pane, (view, _)| {
            let stays = layers.iter().any(|layer| layer.pane == *pane);
            if !stays {
                view.removeFromSuperview();
            }
            stays
        });
        let retint = kept.tint != tint;
        kept.tint = tint;
        for layer in layers {
            if let Some((view, given)) = kept.views.get_mut(&layer.pane) {
                if *given != *layer {
                    view.setFrame(shape_frame(&layer.shape, height));
                    set_radius(view, layer.shape.radius);
                    set_clearness(view, layer.alpha);
                    *given = *layer;
                }
                if retint && let Some(liquid) = glass_view(view) {
                    liquid.setTintColor(Some(&glass_tint(tint)));
                }
                continue;
            }
            let glass = NSGlassEffectView::initWithFrame(main_thread.alloc(), shape_frame(&layer.shape, height));
            glass.setStyle(NSGlassEffectViewStyle::Regular);
            glass.setTintColor(Some(&glass_tint(tint)));
            let view: Retained<NSView> = Retained::into_super(glass);
            set_radius(&view, layer.shape.radius);
            set_clearness(&view, layer.alpha);
            content.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, Some(gpui_view));
            kept.views.insert(layer.pane, (view, *layer));
        }
        if kept.views.is_empty() {
            all.remove(&number);
        }
    });
}

/// How clear a pane's layer is: its alpha, and hidden outright at none, so that it takes no part in the window's composition.
fn set_clearness(view: &NSView, alpha: f32) {
    view.setAlphaValue(f64::from(alpha.clamp(0.0, 1.0)));
    view.setHidden(alpha <= 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::railplan::{behaviour_words, space};

    #[test]
    fn the_numbers_the_plan_asks_with_are_the_ones_the_system_has() {
        for (ours, theirs) in [
            (space::ALL_SPACES, NSWindowCollectionBehavior::CanJoinAllSpaces),
            (space::ACTIVE_SPACE, NSWindowCollectionBehavior::MoveToActiveSpace),
            (space::STATIONARY, NSWindowCollectionBehavior::Stationary),
            (space::IGNORES_CYCLE, NSWindowCollectionBehavior::IgnoresCycle),
            (space::FULL_SCREEN_AUXILIARY, NSWindowCollectionBehavior::FullScreenAuxiliary),
        ] {
            assert_eq!(ours as usize, theirs.0);
        }
    }

    #[test]
    fn the_report_names_each_bit_as_the_system_does() {
        for (bit, name) in [
            (NSWindowCollectionBehavior::CanJoinAllSpaces, "canJoinAllSpaces"),
            (NSWindowCollectionBehavior::MoveToActiveSpace, "moveToActiveSpace"),
            (NSWindowCollectionBehavior::Managed, "managed"),
            (NSWindowCollectionBehavior::Transient, "transient"),
            (NSWindowCollectionBehavior::Stationary, "stationary"),
            (NSWindowCollectionBehavior::ParticipatesInCycle, "participatesInCycle"),
            (NSWindowCollectionBehavior::IgnoresCycle, "ignoresCycle"),
            (NSWindowCollectionBehavior::FullScreenPrimary, "fullScreenPrimary"),
            (NSWindowCollectionBehavior::FullScreenAuxiliary, "fullScreenAuxiliary"),
            (NSWindowCollectionBehavior::FullScreenNone, "fullScreenNone"),
            (NSWindowCollectionBehavior::FullScreenAllowsTiling, "fullScreenAllowsTiling"),
            (NSWindowCollectionBehavior::FullScreenDisallowsTiling, "fullScreenDisallowsTiling"),
            (NSWindowCollectionBehavior::Primary, "primary"),
            (NSWindowCollectionBehavior::Auxiliary, "auxiliary"),
            (NSWindowCollectionBehavior::CanJoinAllApplications, "canJoinAllApplications"),
        ] {
            assert_eq!(behaviour_words(bit.0 as u64), name);
        }
    }

    #[test]
    fn the_glass_of_the_rails_panels_is_tinted_as_much_as_the_windows_own_and_both_read_the_one_table() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let dark = appearance == Appearance::Dark;
            assert_eq!(family_tint(appearance)[3], crate::glass_style::tint_alpha(dark), "{appearance:?}: the rail's panels");
            assert_eq!(crate::theme::Theme::new(appearance).tint[3], crate::glass_style::tint_alpha(dark), "{appearance:?}: the window's own");
        }
    }

    #[test]
    fn the_app_kinds_are_the_numbers_the_system_has() {
        assert_eq!(Policy::from_number(objc2_app_kit::NSApplicationActivationPolicy::Regular.0 as i64), Some(Policy::Regular));
        assert_eq!(Policy::from_number(objc2_app_kit::NSApplicationActivationPolicy::Accessory.0 as i64), Some(Policy::Accessory));
        assert_eq!(Policy::from_number(objc2_app_kit::NSApplicationActivationPolicy::Prohibited.0 as i64), Some(Policy::Prohibited));
    }

    /// What a window kept of its pane glass, with a number standing where a view would.
    fn kept_by(window: u64, views: &[u32]) -> PaneLayers<u8> {
        let glass = PaneGlass { pane: 0, shape: Shape { x: 0.0, y: 0.0, w: 1.0, h: 1.0, radius: 0.0 }, alpha: 1.0 };
        PaneLayers { window: WindowId::from(window), tint: [0.0; 4], views: views.iter().map(|pane| (*pane, (7, PaneGlass { pane: *pane, ..glass }))).collect() }
    }

    #[test]
    fn the_glass_that_a_closed_window_kept_is_forgotten_and_no_other_windows_is() {
        let mut all = HashMap::from([(10, kept_by(1, &[1, 2])), (11, kept_by(2, &[3]))]);
        forget_in(&mut all, WindowId::from(1_u64));
        assert!(!all.contains_key(&10), "the closed window's views are let go");
        assert_eq!(all[&11].views.keys().copied().collect::<Vec<_>>(), [3], "another window keeps its own");
        forget_in(&mut all, WindowId::from(1_u64));
        assert_eq!(all.len(), 1, "forgetting a window twice, or one that kept nothing, changes nothing");
        forget_in(&mut all, WindowId::from(2_u64));
        assert!(all.is_empty());
    }

    #[test]
    fn the_glass_behind_a_closed_window_is_forgotten_and_no_other_windows_is() {
        let of = |window: u64, view: u8| Glassed { window: WindowId::from(window), view };
        let mut all = HashMap::from([(10, of(1, 7)), (11, of(2, 8))]);
        forget_glass_in(&mut all, WindowId::from(1_u64));
        assert!(!all.contains_key(&10), "the closed window's glass is let go");
        assert_eq!(all[&11].view, 8, "another window keeps its own");
        forget_glass_in(&mut all, WindowId::from(1_u64));
        assert_eq!(all.len(), 1, "forgetting a window twice, or one that kept nothing, changes nothing");
        forget_glass_in(&mut all, WindowId::from(2_u64));
        assert!(all.is_empty());
    }

    #[test]
    fn the_glass_is_found_by_the_window_that_made_it_even_when_the_system_has_reused_the_number() {
        // Two windows that were given the same number one after the other: the entry under it is the second's, and closing the first (late) must not take it.
        let mut all = HashMap::from([(10, kept_by(2, &[1]))]);
        forget_in(&mut all, WindowId::from(1_u64));
        assert!(all.contains_key(&10), "the number is the second window's now");
        forget_in(&mut all, WindowId::from(2_u64));
        assert!(all.is_empty());
    }

    #[test]
    fn the_glass_behind_a_window_is_found_by_the_window_that_made_it_even_when_the_system_has_reused_the_number() {
        // The same for the glass behind everything: the entry under a number is the second window's, and the late close of the first window of that number must not take it.
        let mut all = HashMap::from([(10, Glassed { window: WindowId::from(2_u64), view: 8 })]);
        forget_glass_in(&mut all, WindowId::from(1_u64));
        assert!(all.contains_key(&10), "the number is the second window's now");
        forget_glass_in(&mut all, WindowId::from(2_u64));
        assert!(all.is_empty());
    }
}


