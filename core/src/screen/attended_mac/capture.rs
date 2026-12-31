//! Capture one approved target in memory. Only individual windows may use the system tool.

use super::{Display, target};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The system's tool, written out from the root: nothing the current folder could answer is run.
const SCREENCAPTURE: &str = "/usr/sbin/screencapture";

/// How often a picture that is being made is looked at to see whether it is still wanted.
const LOOK_EVERY: Duration = Duration::from_millis(10);

/// The longest that the tool may take for one picture: far more than the picture of a screen takes, and a tool that is not done by then is hung.
pub(super) const LONGEST: Duration = Duration::from_secs(30);

/// Why a picture was not made.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Failed {
    /// What asked for the picture does not stand any more: the tool was ended and waited for, and what it had written is gone.
    GivenUp,
    DisplayExclusion,
    /// The tool did not end in its time: it was ended and waited for, and what it had written is gone.
    TooLong,
    /// The tool could not be run.
    NotRun(String),
    /// The tool ended and there is no picture (the window is gone or is not on a screen, or the system has not let it).
    NoPicture,
}

impl Failed {
    /// What is said of the failure of the picture of `of` (`the window 7`): it says what failed and names no file and no folder.
    pub(super) fn words(&self, of: &str) -> String {
        match self {
            Failed::DisplayExclusion => "ScreenCaptureKit could not exclude Cursio. Check Screen Recording permission or share one window instead.".into(),
            Failed::GivenUp => format!("the picture of {of} was given up: what asked for it does not stand any more"),
            Failed::TooLong => format!("the picture of {of} took too long and was given up"),
            Failed::NotRun(why) => format!("screencapture could not be run: {why}"),
            Failed::NoPicture => format!("{of} could not be pictured"),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ObserveToken {
    window: u32,
    width: usize,
    height: usize,
    limit: u32,
    budget: Option<u64>,
    digest: [u8; 32],
}

fn preferred<T>(available: bool, wanted: &dyn Fn() -> bool, native: impl FnOnce() -> Option<T>,
    fallback: impl FnOnce() -> Option<T>) -> Result<Option<T>, String> {
    let interrupted = "The capture was interrupted";
    if !wanted() { return Err(interrupted.into()); }
    let image = if available { native() } else { None };
    if !wanted() { return Err(interrupted.into()); }
    Ok(image.or_else(fallback))
}

/// Both requests share one deadline. Keep the Objective-C ABI here so the CLI
/// can use still capture without linking the desktop UI or a newer macOS SDK.
mod snapshot {
    use core_graphics::image::CGImage;
    use std::ffi::{c_char, c_void};
    use std::sync::{Arc, atomic::{AtomicPtr, Ordering}};
    use std::time::{Duration, Instant};

    type Id = *mut c_void;
    #[cfg(target_arch = "aarch64")]
    type Bool = bool;
    #[cfg(not(target_arch = "aarch64"))]
    type Bool = i8;

    pub(super) enum Target { Window(u32, i32), Display(u32) }

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn sel_registerName(name: *const c_char) -> Id;
        fn objc_msgSend();
        fn objc_retain(object: Id) -> Id;
        fn objc_release(object: Id);
        fn objc_autoreleasePoolPush() -> Id;
        fn objc_autoreleasePoolPop(pool: Id);
        fn CGImageRetain(image: Id) -> Id;
        fn CGImageRelease(image: Id);
        static _NSConcreteStackBlock: [usize; 32];
        fn dispatch_semaphore_create(value: isize) -> Id;
        fn dispatch_semaphore_signal(semaphore: Id) -> isize;
        fn dispatch_semaphore_wait(semaphore: Id, deadline: u64) -> isize;
        fn dispatch_time(base: u64, nanos: i64) -> u64;
        fn dispatch_release(object: Id);
    }

    // Each call specifies the exact selector signature, including scalar return registers.
    macro_rules! send {
        ($object:expr, $selector:literal, $result:ty $(, $arg:ty => $value:expr)*) => {{
            let invoke = std::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(Id, Id $(, $arg)*) -> $result>(objc_msgSend);
            invoke($object, sel_registerName($selector.as_ptr()) $(, $value)*)
        }};
    }

    struct Pool(Id);
    impl Drop for Pool {
        fn drop(&mut self) {
            // SAFETY: take creates and drops this pool on the same thread.
            unsafe { objc_autoreleasePoolPop(self.0) }
        }
    }

    struct Reply {
        semaphore: Id,
        value: AtomicPtr<c_void>,
        image: bool,
    }

    // SAFETY: dispatch semaphores support concurrent use. The single completion
    // transfers a retained result through the atomic slot, even after timeout.
    unsafe impl Send for Reply {}
    unsafe impl Sync for Reply {}

    impl Drop for Reply {
        fn drop(&mut self) {
            let value = *self.value.get_mut();
            // SAFETY: the last block or waiter releases any unclaimed result.
            unsafe {
                if !value.is_null() {
                    if self.image { CGImageRelease(value) } else { objc_release(value) }
                }
                dispatch_release(self.semaphore);
            }
        }
    }

    // Apple Blocks ABI, BLOCK_HAS_COPY_DISPOSE. A copied completion owns its
    // own Arc count and never points into the waiting thread's stack.
    #[repr(C)]
    struct Descriptor {
        reserved: usize,
        size: usize,
        copy: unsafe extern "C" fn(*mut Block, *const Block),
        dispose: unsafe extern "C" fn(*const Block),
    }
    #[repr(C)]
    struct Block {
        isa: *const usize,
        flags: i32,
        reserved: i32,
        invoke: unsafe extern "C" fn(*const Block, Id, Id),
        descriptor: &'static Descriptor,
        reply: *const Reply,
    }
    static DESCRIPTOR: Descriptor = Descriptor { reserved: 0, size: size_of::<Block>(), copy, dispose };

    unsafe extern "C" fn copy(_: *mut Block, source: *const Block) {
        // SAFETY: the runtime has copied the pointer and the source is live.
        unsafe { Arc::increment_strong_count((*source).reply) }
    }
    unsafe extern "C" fn dispose(block: *const Block) {
        // SAFETY: balances copy for this heap block.
        unsafe { Arc::decrement_strong_count((*block).reply) }
    }
    unsafe extern "C" fn complete(block: *const Block, value: Id, error: Id) {
        // SAFETY: the invoking block owns the reply for this entire callback.
        unsafe {
            let reply = &*(*block).reply;
            if error.is_null() && !value.is_null() {
                let owned = if reply.image { CGImageRetain(value) } else { objc_retain(value) };
                reply.value.store(owned, Ordering::Release);
            }
            dispatch_semaphore_signal(reply.semaphore);
        }
    }

    fn request(image: bool, until: Instant, wanted: &dyn Fn() -> bool, submit: impl FnOnce(*const Block)) -> Option<Id> {
        if !wanted() || Instant::now() >= until { return None; }
        // SAFETY: dispatch returns a new semaphore. A submitted stack block
        // is live throughout submission and copied by the asynchronous API.
        unsafe {
            let semaphore = dispatch_semaphore_create(0);
            if semaphore.is_null() { return None; }
            let reply = Arc::new(Reply { semaphore, value: AtomicPtr::default(), image });
            let block = Block { isa: _NSConcreteStackBlock.as_ptr(), flags: 1 << 25, reserved: 0,
                invoke: complete, descriptor: &DESCRIPTOR, reply: Arc::as_ptr(&reply) };
            submit(&block);
            while wanted() {
                let remaining = until.checked_duration_since(Instant::now())?;
                let nanos = remaining.min(super::LOOK_EVERY).as_nanos() as i64;
                if dispatch_semaphore_wait(semaphore, dispatch_time(0, nanos)) == 0 {
                    if Instant::now() >= until { return None; }
                    let value = reply.value.swap(std::ptr::null_mut(), Ordering::Acquire);
                    return (!value.is_null()).then_some(value);
                }
            }
            None
        }
    }

    #[test]
    fn copied_completion_survives_cancellation() {
        unsafe extern "C" {
            fn _Block_copy(block: *const c_void) -> *const c_void;
            fn _Block_release(block: *const c_void);
        }
        let mut copied = std::ptr::null();
        let wanted = std::cell::Cell::new(true);
        let result = request(false, Instant::now() + Duration::from_secs(3), &|| wanted.get(), |block| {
            // SAFETY: simulate the system retaining a live completion for later delivery.
            copied = unsafe { _Block_copy(block.cast()).cast::<Block>() };
            assert!(!copied.is_null() && copied != block);
            wanted.set(false);
        });
        assert!(result.is_none());
        // SAFETY: the copied block owns the sole remaining reply reference.
        unsafe {
            ((*copied).invoke)(copied, std::ptr::null_mut(), std::ptr::null_mut());
            _Block_release(copied.cast());
        }
    }

    pub(super) fn take(target: Target, (width, height): (f64, f64), wanted: &dyn Fn() -> bool) -> Option<CGImage> {
        let until = Instant::now() + Duration::from_secs(3);
        // SAFETY: the framework probe precedes this call. The pool owns all
        // temporary objects through both requests. Only a retained image escapes.
        unsafe {
            let _pool = Pool(objc_autoreleasePoolPush());
            let content = request(false, until, wanted, |block| {
                send!(objc_getClass(c"SCShareableContent".as_ptr()),
                    c"getShareableContentExcludingDesktopWindows:onScreenWindowsOnly:completionHandler:", (),
                    Bool => false as Bool, Bool => true as Bool, *const Block => block);
            })?;
            send!(content, c"autorelease", Id);
            let elements = |array| (0..send!(array, c"count", usize))
                .map(move |i| send!(array, c"objectAtIndex:", Id, usize => i));
            let own = std::process::id() as i32;
            let class = objc_getClass(c"SCContentFilter".as_ptr());
            let filter = match target {
                Target::Window(id, pid) => {
                    let window = elements(send!(content, c"windows", Id)).find(|&w| send!(w, c"windowID", u32) == id)?;
                    let owner = send!(window, c"owningApplication", Id);
                    if pid == own || send!(owner, c"processID", i32) != pid { return None; }
                    send!(send!(class, c"alloc", Id), c"initWithDesktopIndependentWindow:", Id, Id => window)
                }
                Target::Display(id) => {
                    let display = elements(send!(content, c"displays", Id)).find(|&d| send!(d, c"displayID", u32) == id)?;
                    let excluded = send!(objc_getClass(c"NSMutableArray".as_ptr()), c"array", Id);
                    for app in elements(send!(content, c"applications", Id)) {
                        if send!(app, c"processID", i32) == own { send!(excluded, c"addObject:", (), Id => app); }
                    }
                    // An empty application list creates an unfiltered display capture.
                    if send!(excluded, c"count", usize) == 0 { return None; }
                    let empty = send!(objc_getClass(c"NSArray".as_ptr()), c"array", Id);
                    send!(send!(class, c"alloc", Id), c"initWithDisplay:excludingApplications:exceptingWindows:", Id,
                        Id => display, Id => excluded, Id => empty)
                }
            };
            if filter.is_null() { return None; }
            send!(filter, c"autorelease", Id);
            let scale = f64::from(send!(filter, c"pointPixelScale", f32));
            let (w, h) = ((width * scale).round() as usize, (height * scale).round() as usize);
            if w == 0 || h == 0 || w.saturating_mul(h) > 64 * 1024 * 1024 { return None; }
            let config = send!(objc_getClass(c"SCStreamConfiguration".as_ptr()), c"new", Id);
            if config.is_null() { return None; }
            send!(config, c"autorelease", Id);
            send!(config, c"setWidth:", (), usize => w);
            send!(config, c"setHeight:", (), usize => h);
            send!(config, c"setShowsCursor:", (), Bool => false as Bool);
            send!(config, c"setIgnoreShadowsSingleWindow:", (), Bool => true as Bool);
            let image = request(true, until, wanted, |block| {
                send!(objc_getClass(c"SCScreenshotManager".as_ptr()), c"captureImageWithFilter:configuration:completionHandler:", (),
                    Id => filter, Id => config, *const Block => block);
            })?;
            // core-graphics 0.25 declares CGImage via foreign_type! as a
            // transparent non-null pointer. Its Drop balances CGImageRetain.
            Some(std::mem::transmute::<Id, CGImage>(image))
        }
    }
}

/// A cache hit still requires a fresh capture, the same surface and a live request.
/// None is reserved for a null image from the window server.
pub(super) fn fast(id: u32, limit: u32, budget: Option<u64>, wanted: &dyn Fn() -> bool) -> Result<Option<Vec<u8>>, String> {
    use core_graphics::{geometry::CGRect, window};
    use sha2::{Digest, Sha256};
    use std::sync::Mutex;
    static LAST: Mutex<Option<(ObserveToken, Vec<u8>)>> = Mutex::new(None);
    unsafe extern "C" { static CGRectNull: CGRect; }
    let interrupted = "The capture was interrupted";
    if id == 0 || !wanted() { return Err(interrupted.into()); }
    let before = target::Surface::read(id).ok_or("Restore the window on the current desktop and look again")?;
    let Some(frame) = preferred(crate::screen::doctor::screenshot_available(), wanted,
        || snapshot::take(snapshot::Target::Window(id, before.identity.pid), before.size(), wanted),
        || {
            // SAFETY: Quartz exports this immutable rectangle for the selected window's own bounds.
            window::create_image(unsafe { CGRectNull }, window::kCGWindowListOptionIncludingWindow,
                id, window::kCGWindowImageBoundsIgnoreFraming)
        })? else { return Ok(None) };
    let (width, height) = (frame.width(), frame.height());
    if !wanted() || width == 0 || height == 0 || width.saturating_mul(height) > 64 * 1024 * 1024 {
        return Err(interrupted.into());
    }
    let token = ObserveToken { window: id, width, height, limit, budget,
        digest: Sha256::digest(frame.data().bytes()).into() };
    let cached = LAST.lock().ok().and_then(|last| last.as_ref()
        .filter(|(key, _)| key == &token).map(|(_, png)| png.clone()));
    let fresh = cached.is_none();
    let png = match cached {
        Some(png) => png,
        None => encode(&frame, limit, budget, wanted)?,
    };
    if !before.current() || !wanted() { return Err(interrupted.into()); }
    if fresh && let Ok(mut last) = LAST.lock() { *last = Some((token, png.clone())); }
    Ok(Some(png))
}

fn encode(frame: &core_graphics::image::CGImage, limit: u32, budget: Option<u64>, wanted: &dyn Fn() -> bool) -> Result<Vec<u8>, String> {
    use core_graphics::{base::kCGImageAlphaPremultipliedLast, color_space::CGColorSpace, context::CGContext,
        geometry::{CGPoint, CGRect, CGSize}};
    let (w, h) = (frame.width(), frame.height());
    let extent = if budget.is_some() { w.max(h) } else { w };
    let mut longest = extent.min(limit as usize);
    loop {
        if !wanted() || longest == 0 { return Err("The capture was interrupted".into()); }
        let scaled;
        let image = if extent > longest {
            let (width, height) = ((w * longest / extent).max(1), (h * longest / extent).max(1));
            let bitmap = CGContext::create_bitmap_context(None, width, height, 8, width * 4,
                &CGColorSpace::create_device_rgb(), kCGImageAlphaPremultipliedLast);
            bitmap.draw_image(CGRect::new(&CGPoint::new(0.0, 0.0), &CGSize::new(width as f64, height as f64)), frame);
            scaled = bitmap.create_image().ok_or("The window could not be resized")?;
            &scaled
        } else { frame };
        let png = png_bytes(image).ok_or("The window image could not be encoded")?;
        if budget.is_none_or(|bytes| png.len() as u64 <= bytes) { return Ok(png); }
        let next = longest - longest / 4;
        if next < super::SCREEN_LEAST_SIDE as usize || next >= longest { return Err("The window image is too large".into()); }
        longest = next;
    }
}

/// ImageIO writes to memory in both the desktop app and the standalone screen command.
fn png_bytes(image: &core_graphics::image::CGImage) -> Option<Vec<u8>> {
    use core_foundation::{base::{CFType, CFTypeRef, TCFType}, data::{CFData, CFDataCreateMutable, CFMutableDataRef},
        string::{CFString, CFStringRef}};
    use std::ptr::null;
    #[link(name = "ImageIO", kind = "framework")]
    unsafe extern "C" {
        fn CGImageDestinationCreateWithData(data: CFMutableDataRef, kind: CFStringRef, count: usize, options: CFTypeRef) -> CFTypeRef;
        fn CGImageDestinationAddImage(destination: CFTypeRef, image: CFTypeRef, properties: CFTypeRef);
        fn CGImageDestinationFinalize(destination: CFTypeRef) -> u8;
    }
    let kind = CFString::from_static_string("public.png");
    // SAFETY: both create results are checked and released by their CF owners.
    // Dereferencing CGImage borrows the native CGImageRef through finalization.
    unsafe {
        let buffer = CFDataCreateMutable(null(), 0);
        if buffer.is_null() { return None; }
        let data = CFData::wrap_under_create_rule(buffer);
        let dest = CGImageDestinationCreateWithData(buffer, kind.as_concrete_TypeRef(), 1, null());
        if dest.is_null() { return None; }
        let destination = CFType::wrap_under_create_rule(dest);
        CGImageDestinationAddImage(destination.as_CFTypeRef(), std::ptr::from_ref(&**image).cast(), null());
        if CGImageDestinationFinalize(destination.as_CFTypeRef()) == 0 { return None; }
        Some(data.bytes().to_vec())
    }
}

/// A picture of a window, by its number and never by an area of the screen, in `out`: without the shadow, and without a sound.
pub(super) fn window(id: u32, out: &Path, wanted: &dyn Fn() -> bool) -> Result<(), String> {
    if id == 0 {
        return Err(Failed::NoPicture.words("the window"));
    }
    let before = target::Surface::read(id)
        .ok_or("Restore the window on the current desktop and look again")?;
    let number = id.to_string();
    make(Path::new(SCREENCAPTURE), &["-x", "-o", "-t", "png", "-l", &number], out, wanted, LONGEST).map_err(|failed| match failed {
        Failed::NoPicture => format!("the window {id} could not be pictured (is it minimised, or on another desktop?)"),
        other => other.words(&format!("the window {id}")),
    })?;
    checked(out, before.current(), wanted)
}

/// A successful child exit cannot authorize a picture of a replacement display.
fn checked(out: &Path, unchanged: bool, wanted: &dyn Fn() -> bool) -> Result<(), String> {
    if unchanged && wanted() { return Ok(()) }
    let _ = std::fs::remove_file(out);
    Err("Capture interrupted. Check the window and display layout, then look again".into())
}

// The app filter covers even private panels omitted from SCK's shareable
// windows. Check the independent Window Server inventory around the capture.
fn private_windows() -> Option<Vec<(u32, [f64; 4])>> {
    let own = std::process::id() as i32;
    let mut windows: Vec<_> = super::platform::windows().ok()?.into_iter().filter(|w| w.pid == own)
        .map(|w| (w.id, [w.x, w.y, w.width, w.height])).collect();
    windows.sort_by_key(|w| w.0);
    Some(windows)
}

fn filtered_frame<T: PartialEq>(before: &T, png: Option<Vec<u8>>, after: Option<T>) -> Result<Vec<u8>, Failed> {
    png.filter(|bytes| !bytes.is_empty() && after.as_ref() == Some(before)).ok_or(Failed::DisplayExclusion)
}

pub(super) fn display(display: &Display, out: &Path, wanted: &dyn Fn() -> bool) -> Result<(), String> {
    let before = target::layout(super::read_displays()?)
        .filter(|screens| screens.contains(display))
        .ok_or("The display changed. Choose the screen again")?;
    let private = private_windows().ok_or_else(|| Failed::DisplayExclusion.words("the screen"))?;
    let png = preferred(crate::screen::doctor::screenshot_available(), wanted,
        || snapshot::take(snapshot::Target::Display(display.id), (display.width, display.height), wanted)
            .as_ref().and_then(png_bytes), || None)?;
    let frame = filtered_frame(&private, png, private_windows());
    crate::screen::doctor::DISPLAY_FALLBACK.store(frame.is_err(), std::sync::atomic::Ordering::Relaxed);
    let bytes = frame.map_err(|failed| failed.words("the screen"))?;
    crate::atomic_file::write_quick(out, &bytes, crate::atomic_file::PRIVATE).map_err(|e| crate::io_words::why(&e))?;
    let after = super::read_displays().ok().and_then(target::layout);
    checked(out, after.as_ref() == Some(&before), wanted)
}

/// Cancellation can race with a successful exit between polls.
fn finish(out: &Path, success: bool, wanted: &dyn Fn() -> bool) -> Result<(), Failed> {
    let refusal = if !wanted() {
        Failed::GivenUp
    } else if !success || !out.is_file() {
        Failed::NoPicture
    } else {
        return Ok(());
    };
    let _ = std::fs::remove_file(out);
    Err(refusal)
}

/// Runs `program` with `args` and `out` after them, and waits for it to make the picture in `out`. It is given up as soon as `wanted` says no, or when `longest` has passed: the tool is
/// then ended, waited for, and `out` is taken away, all before this returns. A tool that ends with no success, or with no file, makes no picture and leaves none.
pub(super) fn make(program: &Path, args: &[&str], out: &Path, wanted: &dyn Fn() -> bool, longest: Duration) -> Result<(), Failed> {
    let _ = std::fs::remove_file(out);
    if !wanted() {
        return Err(Failed::GivenUp);
    }
    let mut tool = Command::new(program)
        .args(args)
        .arg(out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| Failed::NotRun(crate::io_words::why(&error)))?;
    let began = Instant::now();
    loop {
        match tool.try_wait() {
            Ok(Some(status)) => return finish(out, status.success(), wanted),
            Ok(None) => {}
            Err(_) => {
                end(&mut tool, out);
                return Err(Failed::NoPicture);
            }
        }
        if !wanted() {
            end(&mut tool, out);
            return Err(Failed::GivenUp);
        }
        if began.elapsed() >= longest {
            end(&mut tool, out);
            return Err(Failed::TooLong);
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

/// The tool is ended and waited for, and what it wrote is taken away: nothing of it runs or is left when this returns.
fn end(tool: &mut Child, out: &Path) {
    let _ = tool.kill();
    let _ = tool.wait();
    let _ = std::fs::remove_file(out);
}

/// A program of the tests' own that stands in for the system's tool, a real child process: it writes its number beside the picture that it is asked for, then the first part of a picture,
/// and then takes its time, as the tool does for a large screen. Nothing of a window or a screen is asked of anything.
#[cfg(any(test, test_support))]
pub(super) const STAND_IN: &str = r#"echo $$ > "$1.pid"; printf part > "$1"; exec /bin/sleep 600"#;

/// What the stand-in tool left when the picture was over, as seen at the moment `make` came back: whether it was run at all, whether its process was gone and whether its file was.
#[cfg(any(test, test_support))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Left {
    pub(super) started: bool,
    pub(super) process_gone: bool,
    pub(super) file_gone: bool,
}

/// Runs the stand-in tool in place of the system's, and says what it left once `make` is back.
#[cfg(any(test, test_support))]
pub(super) fn make_with_the_stand_in(out: &Path, wanted: &dyn Fn() -> bool) -> (Result<(), Failed>, Left) {
    let made = make(Path::new("/bin/sh"), &["-c", STAND_IN, "tool"], out, wanted, LONGEST);
    let number = std::fs::read_to_string(format!("{}.pid", out.display())).ok().and_then(|text| text.trim().parse::<i32>().ok());
    (made, Left { started: number.is_some(), process_gone: number.is_some_and(|pid| !is_there(pid)), file_gone: !out.exists() })
}

/// Whether the process with this number is there: one that was ended and waited for is not.
#[cfg(any(test, test_support))]
pub(super) fn is_there(pid: i32) -> bool {
    // SAFETY: signal 0 asks only whether the process is there; nothing is sent to it.
    unsafe { libc::kill(pid, 0) == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;
    use crate::testkit::slack_for;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn display_requires_a_filtered_frame_and_stable_private_windows() {
        let before = [(7, 42)];
        assert_eq!(filtered_frame(&before, Some(vec![1]), Some(before)), Ok(vec![1]));
        assert_eq!(filtered_frame(&before, None, Some(before)), Err(Failed::DisplayExclusion));
        for after in [None, Some([(8, 42)]), Some([(7, -10)])] {
            assert_eq!(filtered_frame(&before, Some(vec![1]), after), Err(Failed::DisplayExclusion));
        }
    }

    #[test]
    fn native_success_skips_legacy_and_cancellation_never_retries() {
        assert_eq!(preferred(true, &|| true, || Some(1), || panic!()).unwrap(), Some(1));
        assert_eq!(preferred(false, &|| true, || panic!(), || Some(2)).unwrap(), Some(2));
        assert_eq!(preferred(true, &|| true, || None, || Some(2)).unwrap(), Some(2));
        let active = std::cell::Cell::new(true);
        assert!(preferred::<u8>(true, &|| active.get(), || { active.set(false); None }, || panic!()).is_err());
    }

    #[test]
    fn in_memory_capture_respects_each_limit_and_cancellation() {
        use core_graphics::{base::kCGImageAlphaPremultipliedLast, color_space::CGColorSpace, context::CGContext};
        let pixels = CGContext::create_bitmap_context(None, 16, 32, 8, 64,
            &CGColorSpace::create_device_rgb(), kCGImageAlphaPremultipliedLast).create_image().unwrap();
        let size = |budget| {
            let png = encode(&pixels, 8, budget, &|| true).unwrap();
            crate::screen::png_size(&png).unwrap()
        };
        assert_eq!(size(None), (8, 16));
        assert_eq!(size(Some(4096)), (4, 8));
        assert!(encode(&pixels, 8, Some(1), &|| true).is_err());
        assert!(encode(&pixels, 8, None, &|| false).is_err());
    }

    #[test]
    fn cancellation_at_exit_discards_the_file_before_an_authorized_retry() {
        let room = Scratch::new("capture-exit");
        let out = room.create().join("picture.png");
        std::fs::File::create(&out).unwrap();
        assert_eq!(finish(&out, true, &|| false), Err(Failed::GivenUp));
        assert!(!out.exists());
        std::fs::File::create(&out).unwrap();
        assert_eq!(finish(&out, true, &|| true), Ok(()));
        assert!(out.is_file());
    }

    /// A tool of the test's own: `script` is what a real `sh` does, with the file for the picture as its first word.
    fn run(script: &str, out: &Path, wanted: &dyn Fn() -> bool, longest: Duration) -> Result<(), Failed> {
        make(Path::new("/bin/sh"), &["-c", script, "tool"], out, wanted, longest)
    }

    fn number_of(out: &Path) -> i32 {
        std::fs::read_to_string(format!("{}.pid", out.display())).expect("the tool wrote its number").trim().parse().expect("a number")
    }

    #[test]
    fn a_tool_that_makes_the_picture_is_waited_for_and_its_file_is_the_callers() {
        let room = Scratch::new("capture-made");
        let out = room.create().join("picture.png");
        assert_eq!(run(r#"printf png > "$1""#, &out, &|| true, LONGEST), Ok(()));
        assert_eq!(std::fs::read(&out).expect("the file is there"), b"png");
    }

    #[test]
    fn a_tool_that_fails_or_makes_no_picture_says_so_and_leaves_no_file() {
        let room = Scratch::new("capture-fails");
        let out = room.create().join("picture.png");
        assert_eq!(run("exit 3", &out, &|| true, LONGEST), Err(Failed::NoPicture), "a tool that fails");
        assert_eq!(run("exit 0", &out, &|| true, LONGEST), Err(Failed::NoPicture), "a tool that ends well and makes none");
        assert_eq!(run(r#"printf part > "$1"; exit 1"#, &out, &|| true, LONGEST), Err(Failed::NoPicture), "a tool that fails after it wrote");
        assert!(!out.exists(), "what a tool that failed wrote is not left");
        let nowhere = make(&room.join("no-such-tool"), &[], &out, &|| true, LONGEST);
        assert!(matches!(nowhere, Err(Failed::NotRun(_))), "a tool that cannot be run: {nowhere:?}");
    }

    #[test]
    fn a_picture_that_is_not_wanted_when_it_is_asked_for_is_never_begun() {
        let room = Scratch::new("capture-unwanted");
        let out = room.create().join("picture.png");
        assert_eq!(run(r#"echo $$ > "$1.pid"; printf part > "$1""#, &out, &|| false, LONGEST), Err(Failed::GivenUp));
        assert!(!out.exists() && !Path::new(&format!("{}.pid", out.display())).exists(), "the tool was not run");
    }

    #[test]
    fn a_picture_that_is_given_up_after_the_tool_wrote_part_of_it_ends_the_tool_before_this_returns_and_leaves_no_file() {
        let room = Scratch::new("capture-given-up");
        let out = room.create().join("picture.png");
        let stands = Arc::new(AtomicBool::new(true));
        // The person stops once the tool has written part of the picture. Its number was written first, so it is there when the file is.
        let stopping = {
            let (stands, out) = (Arc::clone(&stands), out.clone());
            std::thread::spawn(move || {
                let until = Instant::now() + slack_for(Duration::from_secs(20));
                while !std::fs::metadata(&out).is_ok_and(|file| file.len() > 0) && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(5));
                }
                stands.store(false, Ordering::SeqCst);
            })
        };
        let wanted = {
            let stands = Arc::clone(&stands);
            move || stands.load(Ordering::SeqCst)
        };
        let (made, left) = make_with_the_stand_in(&out, &wanted);
        stopping.join().expect("the thread that stops it ends");
        assert_eq!(made, Err(Failed::GivenUp), "it was not left to end by itself");
        assert_eq!(left, Left { started: true, process_gone: true, file_gone: true }, "the tool was run, was ended and waited for before this returned, and its file is gone");
        assert!(!is_there(number_of(&out)), "seen again later: the same");
        assert!(!out.exists());
    }

    #[test]
    fn a_tool_that_never_ends_is_ended_when_its_time_is_over_and_leaves_no_file() {
        let room = Scratch::new("capture-hung");
        let out = room.create().join("picture.png");
        let hung = run(STAND_IN, &out, &|| true, slack_for(Duration::from_millis(300)));
        assert_eq!(hung, Err(Failed::TooLong));
        assert!(!is_there(number_of(&out)), "the tool was ended and waited for");
        assert!(!out.exists(), "and what it had written is gone");
    }

    #[test]
    fn what_is_said_of_a_picture_that_was_not_made_names_no_file_and_no_folder() {
        let room = Scratch::new("capture-words");
        let folder = room.create().to_string_lossy().into_owned();
        let out = room.join("picture.png");
        for failed in [Failed::GivenUp, Failed::TooLong, Failed::NoPicture, make(&room.join("nothing"), &[], &out, &|| true, LONGEST).unwrap_err()] {
            let said = failed.words("the screen 1");
            assert!(!said.contains(&folder) && !said.contains(".png"), "{said}");
        }
    }
}
