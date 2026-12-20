//! Pointing at the screen: the user draws a frame round something, and the
//! agent in the pane they are in is given a picture of it, and (if they like)
//! what they say about it.
//!
//! This is the sums and the order of things: `region_ui` draws the frame, and
//! the shell takes the picture and types where it is.

use crate::summon::Frame;
use std::path::{Path, PathBuf};

/// A point of the overlay, in points from its top left corner.
pub type Point = (f64, f64);

/// What is framed, in points of the overlay, from its top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// A drag smaller than this, either way, is a click: it frames nothing.
pub const LEAST: f64 = 12.0;

/// The frame between where a drag began and where it is, kept on the screen
/// (`within` is the screen's size).
pub fn between(from: Point, to: Point, within: (f64, f64)) -> Rect {
    let keep = |at: Point| (at.0.clamp(0.0, within.0), at.1.clamp(0.0, within.1));
    let (a, b) = (keep(from), keep(to));
    Rect { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs() }
}

/// Whether the frame is something to take a picture of.
pub fn worth_a_picture(rect: Rect) -> bool {
    rect.w >= LEAST && rect.h >= LEAST
}

/// What a move of the pointer or the button did to a drag, for the overlay to act on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Nothing that the overlay has to show or tell.
    Idle,
    /// The frame changed: it is drawn again.
    Drawn,
    /// The drag ended with a frame that is worth a picture.
    Framed(Rect),
    /// The drag ended with nothing to take: a click, a sliver, or Esc.
    Cancelled,
}

/// The drag that draws the frame, with no window in it: the overlay feeds it what the pointer does and draws what it says.
/// A drag the system no longer holds the button down for has ended, whether or not the release was seen (it is lost when
/// the button comes up over another display), so a frame never follows a pointer that is not dragging.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drag {
    from: Option<Point>,
    frame: Option<Rect>,
}

impl Drag {
    /// The frame as it is now.
    pub fn frame(&self) -> Option<Rect> {
        self.frame
    }

    /// Whether a drag is under way (the tests ask; the window draws what `frame` says).
    #[cfg(test)]
    pub fn going(&self) -> bool {
        self.from.is_some()
    }

    /// The button went down here: a frame begins, over one that was not ended.
    pub fn press(&mut self, at: Point, within: (f64, f64)) -> Step {
        self.from = Some(at);
        self.frame = Some(between(at, at, within));
        Step::Drawn
    }

    /// The pointer moved. `held` is whether the system says the left button is down.
    pub fn moved(&mut self, at: Point, within: (f64, f64), held: bool) -> Step {
        let Some(from) = self.from else {
            return Step::Idle;
        };
        if !held {
            return self.release();
        }
        self.frame = Some(between(from, at, within));
        Step::Drawn
    }

    /// The button came up: the frame is done, or it was only a click. A release with no drag is nothing.
    pub fn release(&mut self) -> Step {
        match (self.from.take(), self.frame.take()) {
            (Some(_), Some(frame)) if worth_a_picture(frame) => Step::Framed(frame),
            (Some(_), _) => Step::Cancelled,
            _ => Step::Idle,
        }
    }

    /// Esc: what is drawn is dropped, and nothing is taken.
    pub fn escape(&mut self) -> Step {
        self.from = None;
        self.frame = None;
        Step::Cancelled
    }
}

/// What the frame measures, to be read beside it.
pub fn size_text(rect: Rect) -> String {
    format!("{} \u{d7} {}", rect.w.round() as i64, rect.h.round() as i64)
}

/// Where the size is written: under the frame's bottom left corner when there
/// is room, else above its top left corner, else inside it.
pub fn label_at(rect: Rect, within: (f64, f64), label: (f64, f64)) -> Point {
    const GAP: f64 = 8.0;
    let x = rect.x.min(within.0 - label.0).max(0.0);
    let below = rect.y + rect.h + GAP;
    let above = rect.y - GAP - label.1;
    let y = if below + label.1 <= within.1 {
        below
    } else if above >= 0.0 {
        above
    } else {
        (rect.y + rect.h - label.1 - GAP).max(rect.y)
    };
    (x, y)
}

/// Where the frame is on the display, for the tool that takes the picture:
/// whole points, from the top left corner of the main display. `screen` is
/// the overlay's screen in the system's coordinates (from the bottom left of
/// the main display), and `main_height` how tall the main display is. The two
/// edges are rounded, not the left edge and the size: that could put the
/// picture a point past the edge that was drawn. A display above or to the
/// left of the main one has a negative origin, and the picture stays on the
/// display whatever the rounding does.
pub fn on_display(rect: Rect, screen: Frame, main_height: f64) -> (i64, i64, i64, i64) {
    let (display_x, display_y) = (screen.x, main_height - (screen.y + screen.h));
    let edge = |value: f64| value.round() as i64;
    let (low_x, low_y) = (edge(display_x), edge(display_y));
    let (high_x, high_y) = (edge(display_x + screen.w), edge(display_y + screen.h));
    let left = edge(display_x + rect.x).clamp(low_x, (high_x - 1).max(low_x));
    let top = edge(display_y + rect.y).clamp(low_y, (high_y - 1).max(low_y));
    let right = edge(display_x + rect.x + rect.w).clamp(left + 1, high_x.max(left + 1));
    let bottom = edge(display_y + rect.y + rect.h).clamp(top + 1, high_y.max(top + 1));
    (left, top, right - left, bottom - top)
}

/// The tool macOS has for pictures of the screen, and what to ask of it: a
/// picture of this part of the screen, without a sound, in a file.
pub fn capture_command(region: (i64, i64, i64, i64), out: &Path) -> (&'static str, Vec<String>) {
    (
        "/usr/sbin/screencapture",
        vec![
            "-x".to_string(),
            "-t".to_string(),
            "png".to_string(),
            format!("-R{},{},{},{}", region.0, region.1, region.2, region.3),
            out.display().to_string(),
        ],
    )
}

/// What the card says when macOS has not let Cursio record the screen: the title, and the one thing to do. The page of the
/// settings is called "Screen & System Audio Recording" from macOS 15 and "Screen Recording" before.
pub const ACCESS_TITLE: &str = tr_const!("Cursio cannot see the screen yet");
pub const ACCESS_TODO: &str = tr_const!("To take a picture of the part you frame, macOS has to let Cursio record the screen. \
    Press Open settings and switch Cursio on under Privacy & Security \u{203a} Screen & System Audio Recording \
    (Screen Recording before macOS 15), then press the key again: macOS may ask to reopen Cursio. \
    It records nothing until you point at something, and only what is inside the frame.");

/// Why a picture could not be taken, in words that say what to do. Where the system has not let Cursio record the screen
/// that is the reason, whatever its tool said of it (it says "could not create image from rect"); what it said stays
/// in brackets for whoever has to look into it.
pub fn explain(why: &str, may_record: bool) -> String {
    if may_record {
        return why.to_string();
    }
    tr_f!(
        "macOS has not let Cursio record the screen. Switch Cursio on under Privacy & Security \u{203a} Screen & System Audio Recording, then point again ({why})",
        why = why
    )
}

// ---- what macOS lets Cursio see --------------------------------------------

/// What a test says of the system's leave to record the screen: 0 is nothing
/// (the system is asked), 1 is yes, 2 is no.
#[cfg(not(test))]
static PRETEND: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
#[cfg(not(test))]
static ASKED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[cfg(test)]
std::thread_local! {
    static PRETEND: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    static ASKED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A test says what the system lets Cursio see, or that it is to be asked.
pub fn pretend_access(allowed: Option<bool>) {
    let value = match allowed {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    };
    #[cfg(not(test))]
    PRETEND.store(value, std::sync::atomic::Ordering::SeqCst);
    #[cfg(test)]
    PRETEND.with(|slot| slot.set(value));
}

/// Whether macOS lets Cursio record the screen. Nothing is asked of the user.
pub fn may_record() -> bool {
    #[cfg(not(test))]
    let pretend = PRETEND.load(std::sync::atomic::Ordering::SeqCst);
    #[cfg(test)]
    let pretend = PRETEND.with(std::cell::Cell::get);
    match pretend {
        1 => return true,
        2 => return false,
        _ => {}
    }
    crate::screen::permissions().is_some_and(|(record, _)| record)
}

/// Has macOS list Cursio among the programs that may be let to record the
/// screen (it asks the user, the first time), and opens the page of the
/// system's settings where that is switched on. A test only notes that it was
/// done.
// Where the block for macOS below is not built, the `return` of a stand-in ends the function and clippy says it is not needed; on a Mac it is
// what keeps a stand-in from asking the system.
#[cfg_attr(not(target_os = "macos"), allow(clippy::needless_return))]
pub fn ask_to_record(stand_in: bool) {
    if stand_in {
        #[cfg(not(test))]
        ASKED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        #[cfg(test)]
        ASKED.with(|slot| slot.set(slot.get() + 1));
        return;
    }
    #[cfg(target_os = "macos")]
    {
        use core_graphics::access::ScreenCaptureAccess;
        if !ScreenCaptureAccess.preflight() {
            ScreenCaptureAccess.request();
        }
        if let Ok(child) = std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
            .spawn()
        {
            crate::os_process::leave_to_itself(child);
        }
    }
}

/// How many times a test has had the system asked.
pub fn times_asked() -> u32 {
    #[cfg(not(test))]
    {
        ASKED.load(std::sync::atomic::Ordering::SeqCst)
    }
    #[cfg(test)]
    {
        ASKED.with(std::cell::Cell::get)
    }
}

// ---- the pictures --------------------------------------------------------

/// Takes the picture of a part of the display into a file, and says why it
/// could not. `stand_in` writes a one-pixel picture instead: a test has no
/// screen, and must not touch the real one.
pub fn take(area: (i64, i64, i64, i64), out: &Path, stand_in: bool) -> Result<(), String> {
    if let Some(dir) = out.parent() {
        make_dir(dir).map_err(|error| {
            tr_f!("{folder} cannot be made: {why}", folder = dir.display(), why = crate::io_words::why(&crate::atomic_file::folder_cause(dir, error)))
        })?;
    }
    let _ = std::fs::remove_file(out);
    if stand_in {
        std::fs::write(out, placeholder()).map_err(|error| tr_f!("{path} cannot be written: {why}", path = out.display(), why = crate::io_words::why(&error)))?;
    } else {
        if !cfg!(target_os = "macos") {
            return Err(tr!("the screen can only be pictured on a Mac").to_string());
        }
        let (tool, args) = capture_command(area, out);
        let done = std::process::Command::new(tool)
            .args(args)
            .output()
            .map_err(|error| tr_f!("screencapture could not be run: {why}", why = crate::io_words::why(&error)))?;
        let said = String::from_utf8_lossy(&done.stderr).trim().to_string();
        if !done.status.success() || !out.exists() {
            return Err(if said.is_empty() { tr!("screencapture made no picture").to_string() } else { said });
        }
    }
    // What was on the screen is for the user, and the agent they pointed it out to.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(out, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// A directory that only the user can look into, with the ones above it.
fn make_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir)
    }
}

/// How many pictures are kept: the newest ones, and no more of them than `KEEP_BYTES` (a picture of a Retina display is
/// some megabytes, and nobody looks at the old ones).
pub const KEEP: usize = 50;

/// How many bytes of pictures are kept.
pub const KEEP_BYTES: u64 = 200 << 20;

/// Where the pictures are put. A place without spaces in its name, for the
/// path to be typed as it is (the support directory of an app has one).
pub fn directory() -> PathBuf {
    directory_in(std::env::var_os("CURSIO_HOME"))
}

/// `directory` for the home of Cursio that is given (`CURSIO_HOME`, or none where the person has not moved it). A card of what stays that is made in a pane of a safe start gives the home of the person's
/// own Cursio that the window was told of, or none, whatever the environment of the pane says, so that it names the folder of the person's own pictures and not the one under the empty folder of that
/// window (`uninstall::persons_folders`).
pub fn directory_in(cursio_home: Option<std::ffi::OsString>) -> PathBuf {
    if let Some(home) = cursio_home {
        return PathBuf::from(home).join("points");
    }
    // With no `HOME` it is the password file's home, never `/tmp` (anyone's: `config::home_of`).
    let home = crate::config::home_of(crate::os_paths::home_var());
    if cfg!(target_os = "macos") {
        home.join("Library").join("Caches").join("Cursio").join("points")
    } else {
        crate::os_paths::xdg_folder(std::env::var_os("XDG_CACHE_HOME"))
            .unwrap_or_else(|| home.join(".cache"))
            .join("cursio").join("points")
    }
}

/// The name of a picture taken at a time, which sorts as time does.
pub fn picture_name(unix_secs: u64, counter: u32) -> String {
    format!("point-{unix_secs:012}-{counter:03}.png")
}

/// Puts the oldest pictures away, for at most `keep` of them and `bytes` of them to be left; the ones that are not
/// ours stay where they are. The newest is always kept, however big it is: it is the one that was just taken.
pub fn prune(dir: &Path, keep: usize, bytes: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut ours: Vec<(PathBuf, u64)> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.file_name().to_str().is_some_and(|name| name.starts_with("point-") && name.ends_with(".png"))
        })
        .map(|entry| (entry.path(), entry.metadata().map_or(0, |meta| meta.len())))
        .collect();
    ours.sort();
    // From the newest back: what is kept is a run of the newest, so once one is put away all older ones go too.
    let mut used = 0_u64;
    for (nth, (path, size)) in ours.iter().rev().enumerate() {
        used = used.saturating_add(*size);
        if nth >= keep || (nth > 0 && used > bytes) {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// A path as it is typed to an agent: with what a shell or a prompt would
/// take apart written with a backslash before it, as a file dropped on a
/// terminal is.
pub fn typed(path: &Path) -> String {
    let mut out = String::new();
    for ch in path.display().to_string().chars() {
        let plain = ch.is_ascii_alphanumeric() || "/_.-+@%:,=~".contains(ch) || !ch.is_ascii();
        if !plain {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// What a picture is made of when there is no screen to take it of (a test):
/// a one-pixel PNG, written out here so that it is a real one.
pub fn placeholder() -> Vec<u8> {
    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xffff_ffff_u32;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
            }
        }
        !crc
    }
    fn adler32(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1_u32, 0_u32);
        for &byte in data {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc32(&body).to_be_bytes());
    }
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    // One pixel, 8 bits of red, green, blue and alpha.
    chunk(&mut png, b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0]);
    // Its one line: the filter (none), then the pixel; in a zlib stream that
    // is one stored block.
    let raw = [0_u8, 0x2b, 0x2d, 0x33, 0xff];
    let mut zlib = vec![0x78, 0x01, 0x01, raw.len() as u8, 0, !(raw.len() as u8), 0xff];
    zlib.extend(raw);
    zlib.extend(adler32(&raw).to_be_bytes());
    chunk(&mut png, b"IDAT", &zlib);
    chunk(&mut png, b"IEND", &[]);
    png
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_kept_on_the_screen_whichever_way_it_is_drawn() {
        let screen = (1000.0, 600.0);
        let down_right = between((100.0, 100.0), (300.0, 250.0), screen);
        let up_left = between((300.0, 250.0), (100.0, 100.0), screen);
        assert_eq!(down_right, Rect { x: 100.0, y: 100.0, w: 200.0, h: 150.0 });
        assert_eq!(down_right, up_left);
        // Dragged past the edges, it stops at them.
        let out = between((900.0, 500.0), (1400.0, 900.0), screen);
        assert_eq!(out, Rect { x: 900.0, y: 500.0, w: 100.0, h: 100.0 });
        let out = between((100.0, 100.0), (-50.0, -50.0), screen);
        assert_eq!(out, Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 });
    }

    #[test]
    fn a_click_or_a_sliver_frames_nothing() {
        assert!(!worth_a_picture(between((10.0, 10.0), (10.0, 10.0), (500.0, 500.0))));
        assert!(!worth_a_picture(between((10.0, 10.0), (200.0, 14.0), (500.0, 500.0))));
        assert!(worth_a_picture(between((10.0, 10.0), (30.0, 30.0), (500.0, 500.0))));
    }

    #[test]
    fn the_size_is_read_as_a_person_reads_it() {
        assert_eq!(size_text(Rect { x: 0.0, y: 0.0, w: 640.4, h: 379.6 }), "640 \u{d7} 380");
    }

    #[test]
    fn the_size_is_written_where_there_is_room() {
        let screen = (1000.0, 600.0);
        let label = (80.0, 22.0);
        // In the middle: under the frame.
        let under = label_at(Rect { x: 100.0, y: 100.0, w: 200.0, h: 100.0 }, screen, label);
        assert_eq!(under, (100.0, 208.0));
        // The frame runs to the bottom: above it.
        let above = label_at(Rect { x: 100.0, y: 300.0, w: 200.0, h: 300.0 }, screen, label);
        assert_eq!(above, (100.0, 270.0));
        // It fills the screen: inside, at the bottom.
        let inside = label_at(Rect { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 }, screen, label);
        assert_eq!(inside, (0.0, 570.0));
        // Near the right edge, it does not leave the screen.
        let right = label_at(Rect { x: 960.0, y: 100.0, w: 40.0, h: 40.0 }, screen, label);
        assert_eq!(right.0, 920.0);
    }

    #[test]
    fn a_frame_is_put_on_the_display_from_the_top_left_of_the_main_one() {
        // The main display, 1710 x 1107: its frame starts at the bottom left.
        let main = Frame { x: 0.0, y: 0.0, w: 1710.0, h: 1107.0 };
        assert_eq!(on_display(Rect { x: 100.0, y: 50.0, w: 300.0, h: 200.0 }, main, 1107.0), (100, 50, 300, 200));
        // A display to the right, a little higher than the main one.
        let right = Frame { x: 1710.0, y: 200.0, w: 1920.0, h: 1080.0 };
        assert_eq!(
            on_display(Rect { x: 10.0, y: 20.0, w: 300.0, h: 200.0 }, right, 1107.0),
            (1720, 1107 - 1280 + 20, 300, 200)
        );
        // A frame is never empty.
        assert_eq!(on_display(Rect { x: 0.0, y: 0.0, w: 0.2, h: 0.2 }, main, 1107.0), (0, 0, 1, 1));
    }

    #[test]
    fn a_display_above_or_left_of_the_main_one_has_a_negative_origin_and_the_frame_follows_it() {
        // 1710 x 1107 is the main display; 1920 x 1080 sits to its left with its top 27 points below the main one's top.
        let left = Frame { x: -1920.0, y: 0.0, w: 1920.0, h: 1080.0 };
        assert_eq!(on_display(Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 }, left, 1107.0), (-1920, 27, 100, 100));
        assert_eq!(on_display(Rect { x: 1820.0, y: 980.0, w: 100.0, h: 100.0 }, left, 1107.0), (-100, 1007, 100, 100));
        // One above the main display: its top is above the main display's top.
        let above = Frame { x: 0.0, y: 1107.0, w: 1710.0, h: 1000.0 };
        assert_eq!(on_display(Rect { x: 5.0, y: 5.0, w: 50.0, h: 50.0 }, above, 1107.0), (5, -995, 50, 50));
        // One below the main display, the main one being the taller: its top is under the main display's bottom.
        let below = Frame { x: 100.0, y: -800.0, w: 1280.0, h: 800.0 };
        assert_eq!(on_display(Rect { x: 0.0, y: 0.0, w: 640.0, h: 400.0 }, below, 1107.0), (100, 1107, 640, 400));
    }

    #[test]
    fn the_edges_are_rounded_and_never_put_the_picture_past_what_was_drawn() {
        let main = Frame { x: 0.0, y: 0.0, w: 1710.0, h: 1107.0 };
        // 10.6 .. 111.2 across, 10.4 .. 60.6 down: the edges are 11, 111, 10, 61, and not 11 + round(100.6).
        let rect = Rect { x: 10.6, y: 10.4, w: 100.6, h: 50.2 };
        assert_eq!(on_display(rect, main, 1107.0), (11, 10, 100, 51));
        // A frame that reaches the edge of the display stays on it, whichever way the rounding goes.
        let corner = Rect { x: 1709.6, y: 1106.6, w: 0.4, h: 0.4 };
        assert_eq!(on_display(corner, main, 1107.0), (1709, 1106, 1, 1));
        // And one that was drawn out of the display is brought back on it (nothing draws one, but the sums are the safety).
        let out = Rect { x: 1800.0, y: -30.0, w: 50.0, h: 50.0 };
        let (x, y, w, h) = on_display(out, main, 1107.0);
        assert!(x >= 0 && y >= 0 && x + w <= 1710 && y + h <= 1107 && w >= 1 && h >= 1, "{x} {y} {w} {h}");
    }

    #[test]
    fn what_is_asked_of_the_tool_is_never_empty_or_off_the_display_for_odd_numbers() {
        let main = Frame { x: 0.0, y: 0.0, w: 1710.0, h: 1107.0 };
        let odd = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0e12, 1.0e12, 0.0, -0.0, 1.0e-9, 0.5, 1709.5];
        for x in odd {
            for w in odd {
                let (left, top, width, height) = on_display(Rect { x, y: x, w, h: w }, main, 1107.0);
                assert!(width >= 1 && height >= 1, "{x} {w}: {width} x {height}");
                assert!(left >= 0 && top >= 0, "{x} {w}: {left} {top}");
            }
        }
    }

    #[test]
    fn a_drag_draws_a_frame_and_a_release_ends_it() {
        let within = (1000.0, 600.0);
        let mut drag = Drag::default();
        assert_eq!(drag.moved((50.0, 50.0), within, false), Step::Idle);
        assert_eq!(drag.moved((50.0, 50.0), within, true), Step::Idle);
        assert_eq!(drag.release(), Step::Idle);
        assert_eq!(drag.press((100.0, 100.0), within), Step::Drawn);
        assert!(drag.going());
        assert_eq!(drag.moved((300.0, 250.0), within, true), Step::Drawn);
        assert_eq!(drag.frame(), Some(Rect { x: 100.0, y: 100.0, w: 200.0, h: 150.0 }));
        assert_eq!(drag.release(), Step::Framed(Rect { x: 100.0, y: 100.0, w: 200.0, h: 150.0 }));
        assert!(!drag.going());
        assert_eq!(drag.frame(), None);
        // The release is only the once.
        assert_eq!(drag.release(), Step::Idle);
        // Up and to the left of where it began, and past the edge: the frame stops at the edge.
        drag.press((100.0, 100.0), within);
        drag.moved((-40.0, 900.0), within, true);
        assert_eq!(drag.frame(), Some(Rect { x: 0.0, y: 100.0, w: 100.0, h: 500.0 }));
    }

    #[test]
    fn a_click_a_sliver_and_esc_end_a_drag_with_nothing_to_take() {
        let within = (1000.0, 600.0);
        let mut drag = Drag::default();
        drag.press((10.0, 10.0), within);
        assert_eq!(drag.release(), Step::Cancelled);
        drag.press((10.0, 10.0), within);
        drag.moved((400.0, 14.0), within, true);
        assert_eq!(drag.release(), Step::Cancelled);
        drag.press((10.0, 10.0), within);
        drag.moved((400.0, 300.0), within, true);
        assert_eq!(drag.escape(), Step::Cancelled);
        assert_eq!(drag.frame(), None);
        // Esc with nothing drawn is a cancel too, and what comes after is nothing.
        assert_eq!(drag.escape(), Step::Cancelled);
        assert_eq!(drag.release(), Step::Idle);
    }

    #[test]
    fn a_frame_does_not_follow_a_pointer_that_is_no_longer_dragging() {
        let within = (1000.0, 600.0);
        let mut drag = Drag::default();
        drag.press((100.0, 100.0), within);
        drag.moved((300.0, 300.0), within, true);
        // The button came up where the overlay did not see it: the next move says it is not held, and that is the end.
        assert_eq!(drag.moved((700.0, 500.0), within, false), Step::Framed(Rect { x: 100.0, y: 100.0, w: 200.0, h: 200.0 }));
        assert!(!drag.going());
        // And the moves after it change nothing.
        assert_eq!(drag.moved((900.0, 590.0), within, true), Step::Idle);
        assert_eq!(drag.frame(), None);
        // Pressing again over a drag that was never ended begins a new frame, from the new place.
        drag.press((10.0, 10.0), within);
        drag.press((500.0, 400.0), within);
        drag.moved((600.0, 500.0), within, true);
        assert_eq!(drag.frame(), Some(Rect { x: 500.0, y: 400.0, w: 100.0, h: 100.0 }));
    }

    #[test]
    fn pictures_are_kept_by_count_and_by_bytes_and_the_newest_always() {
        let dir = std::env::temp_dir().join(format!("cursio-points-bytes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let names = |dir: &Path| {
            let mut left: Vec<String> = std::fs::read_dir(dir)
                .unwrap()
                .filter_map(Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect();
            left.sort();
            left
        };
        // Five pictures of 100 bytes: the bytes allow 250, so the newest two stay, and the count would have let all of them.
        for secs in 1..=5 {
            std::fs::write(dir.join(picture_name(secs, 0)), vec![0_u8; 100]).unwrap();
        }
        std::fs::write(dir.join("keep.txt"), vec![0_u8; 10_000]).unwrap();
        prune(&dir, 50, 250);
        assert_eq!(names(&dir), ["keep.txt".to_string(), picture_name(4, 0), picture_name(5, 0)]);
        // The newest stays when it alone is over the bound, and the older ones go.
        std::fs::write(dir.join(picture_name(6, 0)), vec![0_u8; 1000]).unwrap();
        prune(&dir, 50, 250);
        assert_eq!(names(&dir), ["keep.txt".to_string(), picture_name(6, 0)]);
        // A folder that is not there is nothing to look into, and a count of nought keeps none of ours.
        prune(&dir.join("not-there"), 1, 1);
        prune(&dir, 0, u64::MAX);
        assert_eq!(names(&dir), ["keep.txt".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
        // The bounds are the ones the owner chose.
        assert_eq!((KEEP, KEEP_BYTES), (50, 200 << 20));
    }

    #[test]
    fn what_to_do_about_a_screen_that_cannot_be_seen_is_said_the_same_everywhere() {
        // Where the system lets Cursio record, what the tool said is what is told.
        assert_eq!(explain("could not create image from rect", true), "could not create image from rect");
        // Where it does not, the one thing to do is told, and what the tool said is kept for whoever looks into it.
        let told = explain("could not create image from rect", false);
        assert!(told.starts_with("macOS has not let Cursio record the screen. Switch Cursio on under Privacy & Security"), "{told}");
        assert!(told.contains("Screen & System Audio Recording"), "{told}");
        assert!(told.ends_with("(could not create image from rect)"), "{told}");
        // The card says it too, and names the page as both versions of macOS do.
        assert!(ACCESS_TODO.contains("Open settings") && ACCESS_TODO.contains("Screen & System Audio Recording"));
        assert!(ACCESS_TODO.contains("Screen Recording before macOS 15"));
        assert!(!ACCESS_TITLE.is_empty() && !ACCESS_TODO.contains("  "), "{ACCESS_TODO}");
    }

    #[test]
    fn the_picture_is_asked_of_the_systems_own_tool() {
        let (tool, args) = capture_command((10, 20, 300, 200), Path::new("/tmp/x/point.png"));
        assert_eq!(tool, "/usr/sbin/screencapture");
        assert_eq!(args, ["-x", "-t", "png", "-R10,20,300,200", "/tmp/x/point.png"]);
    }

    #[test]
    fn the_pictures_are_named_for_the_time_and_the_newest_are_kept() {
        assert!(picture_name(5, 0) < picture_name(10, 0));
        assert!(picture_name(10, 2) < picture_name(10, 11));
        let dir = std::env::temp_dir().join(format!("cursio-points-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for secs in 1..=5 {
            std::fs::write(dir.join(picture_name(secs, 0)), b"x").unwrap();
        }
        std::fs::write(dir.join("notes.txt"), b"not ours").unwrap();
        prune(&dir, 3, u64::MAX);
        let mut left: Vec<String> =
            std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["notes.txt".to_string(), picture_name(3, 0), picture_name(4, 0), picture_name(5, 0)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_path_is_typed_so_that_a_prompt_does_not_take_it_apart() {
        assert_eq!(typed(Path::new("/Users/me/Library/Caches/Cursio/points/point-1.png")), "/Users/me/Library/Caches/Cursio/points/point-1.png");
        assert_eq!(typed(Path::new("/Users/me/Application Support/a (1).png")), "/Users/me/Application\\ Support/a\\ \\(1\\).png");
        assert_eq!(typed(Path::new("/tmp/\u{43f}\u{443}\u{442}\u{44c}/x.png")), "/tmp/\u{43f}\u{443}\u{442}\u{44c}/x.png");
    }

    #[test]
    fn a_test_takes_a_stand_in_picture_and_touches_no_screen() {
        let dir = std::env::temp_dir().join(format!("cursio-take-test-{}", std::process::id()));
        let out = dir.join(picture_name(7, 1));
        take((0, 0, 10, 10), &out, true).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), placeholder());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&out).unwrap().permissions().mode() & 0o777, 0o600);
            assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        }
        // Taking it again puts the new one in the old one's place.
        take((0, 0, 10, 10), &out, true).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_test_says_of_the_systems_leave_is_what_it_is() {
        pretend_access(Some(false));
        assert!(!may_record());
        pretend_access(Some(true));
        assert!(may_record());
        let before = times_asked();
        ask_to_record(true);
        assert_eq!(times_asked(), before + 1);
        pretend_access(None);
        std::thread::scope(|s| {
            let a = s.spawn(|| {
                for _ in 0..200 {
                    pretend_access(Some(true));
                    assert!(may_record());
                }
                pretend_access(None);
            });
            let b = s.spawn(|| {
                for _ in 0..200 {
                    pretend_access(Some(false));
                    assert!(!may_record());
                }
                pretend_access(None);
            });
            a.join().unwrap();
            b.join().unwrap();
        });
    }

    #[test]
    fn the_key_it_comes_with_is_a_key_and_none_of_the_others() {
        use crate::config::Config;
        let config = Config::parse("").unwrap();
        // Mended to the NEW fact (b1929): a PC has no key for the inbox at the start (`rail.key` is empty there), so what is read in its place is the key that the switch of the
        // Shortcuts page sets (`config::ANSWER_KEY`), the default of every other system.
        let keys: Vec<_> = [config.hotkey.key.as_str(), config.voice.key.as_str(), crate::config::ANSWER_KEY, config.region.key.as_str()]
            .into_iter()
            .map(|spec| crate::hotkey::parse(spec).unwrap_or_else(|error| panic!("{spec}: {error}")))
            .collect();
        for (ix, key) in keys.iter().enumerate() {
            assert!(!keys[..ix].contains(key), "{} is used twice", key.describe());
        }
    }

    #[test]
    fn the_stand_in_for_a_picture_is_a_whole_png() {
        let png = placeholder();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        // The end chunk of every PNG is the same twelve bytes.
        assert_eq!(&png[png.len() - 12..], b"\0\0\0\0IEND\xaeB`\x82");
        // And the system's own tool reads it, where there is one.
        #[cfg(target_os = "macos")]
        {
            let path = std::env::temp_dir().join(format!("cursio-placeholder-{}.png", std::process::id()));
            std::fs::write(&path, &png).unwrap();
            let said = std::process::Command::new("/usr/bin/sips").args(["-g", "pixelWidth"]).arg(&path).output().unwrap();
            let _ = std::fs::remove_file(&path);
            assert!(String::from_utf8_lossy(&said.stdout).contains("pixelWidth: 1"), "{said:?}");
        }
    }

    #[test]
    fn the_pictures_are_under_the_home_that_is_given_and_not_under_the_one_that_the_environment_has() {
        // A card made in a pane of a safe start is given the home of the person's own Cursio, and the environment of that pane has the folder of the window at `CURSIO_HOME`: the card names the first.
        assert_eq!(directory_in(Some(std::ffi::OsString::from("/data/ann"))), PathBuf::from("/data/ann").join("points"));
    }
}
