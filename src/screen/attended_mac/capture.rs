//! Capture the selected window in memory. The cancellable system tool handles displays
//! and windows for which the window server returns no image.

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
    // SAFETY: Quartz exports this immutable rectangle for the selected window's own bounds.
    let Some(frame) = window::create_image(unsafe { CGRectNull }, window::kCGWindowListOptionIncludingWindow,
        id, window::kCGWindowImageBoundsIgnoreFraming) else { return Ok(None) };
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

/// The whole of a screen, in `out`. The area is named by its place in the points of the screen, which does not depend on how the system numbers its displays.
pub(super) fn display(display: &Display, out: &Path, wanted: &dyn Fn() -> bool) -> Result<(), String> {
    let before = target::layout(super::read_displays()?)
        .filter(|screens| screens.contains(display))
        .ok_or("The display changed. Choose the screen again")?;
    let area = format!(
        "-R{},{},{},{}",
        display.x.round() as i64,
        display.y.round() as i64,
        display.width.round() as i64,
        display.height.round() as i64
    );
    make(Path::new(SCREENCAPTURE), &["-x", "-t", "png", &area], out, wanted, LONGEST).map_err(|failed| failed.words(&format!("the screen {}", display.id)))?;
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
#[cfg(test)]
pub(super) const STAND_IN: &str = r#"echo $$ > "$1.pid"; printf part > "$1"; exec /bin/sleep 600"#;

/// What the stand-in tool left when the picture was over, as seen at the moment `make` came back: whether it was run at all, whether its process was gone and whether its file was.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Left {
    pub(super) started: bool,
    pub(super) process_gone: bool,
    pub(super) file_gone: bool,
}

/// Runs the stand-in tool in place of the system's, and says what it left once `make` is back.
#[cfg(test)]
pub(super) fn make_with_the_stand_in(out: &Path, wanted: &dyn Fn() -> bool) -> (Result<(), Failed>, Left) {
    let made = make(Path::new("/bin/sh"), &["-c", STAND_IN, "tool"], out, wanted, LONGEST);
    let number = std::fs::read_to_string(format!("{}.pid", out.display())).ok().and_then(|text| text.trim().parse::<i32>().ok());
    (made, Left { started: number.is_some(), process_gone: number.is_some_and(|pid| !is_there(pid)), file_gone: !out.exists() })
}

/// Whether the process with this number is there: one that was ended and waited for is not.
#[cfg(test)]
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
