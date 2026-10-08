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
/// the main display), and `main_height` how tall the main display is.
pub fn on_display(rect: Rect, screen: Frame, main_height: f64) -> (i64, i64, i64, i64) {
    let left = screen.x + rect.x;
    let top = (main_height - (screen.y + screen.h)) + rect.y;
    (left.round() as i64, top.round() as i64, (rect.w.round() as i64).max(1), (rect.h.round() as i64).max(1))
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

// ---- what macOS lets Cursio see --------------------------------------------

/// What a test says of the system's leave to record the screen: 0 is nothing
/// (the system is asked), 1 is yes, 2 is no.
static PRETEND: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// A test says what the system lets Cursio see, or that it is to be asked.
pub fn pretend_access(allowed: Option<bool>) {
    let value = match allowed {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    };
    PRETEND.store(value, std::sync::atomic::Ordering::SeqCst);
}

/// Whether macOS lets Cursio record the screen. Nothing is asked of the user.
pub fn may_record() -> bool {
    match PRETEND.load(std::sync::atomic::Ordering::SeqCst) {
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
pub fn ask_to_record(stand_in: bool) {
    if stand_in {
        ASKED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        return;
    }
    #[cfg(target_os = "macos")]
    {
        use core_graphics::access::ScreenCaptureAccess;
        if !ScreenCaptureAccess.preflight() {
            ScreenCaptureAccess.request();
        }
        let _ = std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
            .spawn();
    }
}

/// How many times a test has had the system asked.
static ASKED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// How many times a test has had the system asked.
pub fn times_asked() -> u32 {
    ASKED.load(std::sync::atomic::Ordering::SeqCst)
}

// ---- the pictures --------------------------------------------------------

/// Takes the picture of a part of the display into a file, and says why it
/// could not. `stand_in` writes a one-pixel picture instead: a test has no
/// screen, and must not touch the real one.
pub fn take(area: (i64, i64, i64, i64), out: &Path, stand_in: bool) -> Result<(), String> {
    if let Some(dir) = out.parent() {
        make_dir(dir).map_err(|error| format!("{} cannot be made: {error}", dir.display()))?;
    }
    let _ = std::fs::remove_file(out);
    if stand_in {
        std::fs::write(out, placeholder()).map_err(|error| format!("{} cannot be written: {error}", out.display()))?;
    } else {
        if !cfg!(target_os = "macos") {
            return Err("the screen can only be pictured on a Mac".to_string());
        }
        let (tool, args) = capture_command(area, out);
        let done = std::process::Command::new(tool)
            .args(args)
            .output()
            .map_err(|error| format!("screencapture could not be run: {error}"))?;
        let said = String::from_utf8_lossy(&done.stderr).trim().to_string();
        if !done.status.success() || !out.exists() {
            return Err(if said.is_empty() { "screencapture made no picture".to_string() } else { said });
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

/// How many pictures are kept: the newest ones.
pub const KEEP: usize = 30;

/// Where the pictures are put. A place without spaces in its name, for the
/// path to be typed as it is (the support directory of an app has one).
pub fn directory() -> PathBuf {
    if std::env::var_os("CURSIO_HOME").is_some() {
        return crate::config::data_dir().join("points");
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
    if cfg!(target_os = "macos") {
        home.join("Library/Caches/Cursio/points")
    } else {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".cache"))
            .join("cursio/points")
    }
}

/// The name of a picture taken at a time, which sorts as time does.
pub fn picture_name(unix_secs: u64, counter: u32) -> String {
    format!("point-{unix_secs:012}-{counter:03}.png")
}

/// Puts the oldest pictures away, for `keep` to be left; the ones that are
/// not ours stay where they are.
pub fn prune(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut ours: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("point-") && name.ends_with(".png"))
        })
        .collect();
    ours.sort();
    let extra = ours.len().saturating_sub(keep);
    for path in ours.into_iter().take(extra) {
        let _ = std::fs::remove_file(path);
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
        prune(&dir, 3);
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
    }

    #[test]
    fn the_key_it_comes_with_is_a_key_and_none_of_the_others() {
        use crate::config::Config;
        let config = Config::parse("").unwrap();
        let keys: Vec<_> = [&config.hotkey.key, &config.voice.key, &config.rail.key, &config.region.key]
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
}
