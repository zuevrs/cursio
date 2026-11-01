//! The log of a hand (`fix162_thread_scroll_jumps`, t7). The owner's recording is a video of 60 frames a second: it shows what the list DID, and
//! nothing of what his hand GAVE it (how large a pad's events are, how many arrive in a frame, when a gesture begins and ends). With
//! `CURSIO_SCROLL_LOG=PATH` in the environment of the window the Thread appends to that file ONE line for each wheel event that falls on its
//! list and ONE line for each frame in which the place of the list, whether it is scrolled up, the room under its end or the way back to the
//! latest changed. Where the variable is not set (the way it is for everyone) nothing is opened, written or kept: the check is one branch on a
//! value that is read once.
//!
//! Lines are tab-separated (each tab is written `\t` here, so that the lines read the same in every editor) and begin with the milliseconds
//! since the first line was asked for:
//!
//! ```text
//! 1204\twheel\tpixels\t0.00,8.00\tmoved\t412.0,300.5
//! 1205\tframe\titem=14+36.5\tup=true\troom=0.0\tpill=true
//! ```
//!
//! A wheel line says the kind of the delta (`pixels` for a pad, `lines` for a wheel with notches), the delta as the system gave it (x,y), the
//! phase of the touch (`started`, `moved`, `ended`, `cancelled`; a wheel with notches has none and says `moved`) and where the pointer was, in the window's
//! points. A frame line says where the list is (the item at its top and how far into it, as GPUI keeps the place), and the three things that
//! the Thread draws from it.

use gpui_kit::{Pixels, Point, ScrollDelta, ScrollWheelEvent, TouchPhase};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

/// The file that `CURSIO_SCROLL_LOG` names, read once; none where the variable is not set or is empty.
pub(super) fn path() -> Option<&'static Path> {
    static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    PATH.get_or_init(|| std::env::var_os("CURSIO_SCROLL_LOG").filter(|value| !value.is_empty()).map(PathBuf::from)).as_deref()
}

/// Milliseconds since the log was first asked for: its own zero, so that a log of a long session starts at 0.
pub(super) fn now_ms() -> u128 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis()
}

/// One wheel event as a line.
pub(super) fn wheel_line(ms: u128, delta: ScrollDelta, phase: TouchPhase, at: Point<Pixels>) -> String {
    let (kind, x, y) = match delta {
        ScrollDelta::Pixels(by) => ("pixels", f32::from(by.x), f32::from(by.y)),
        ScrollDelta::Lines(by) => ("lines", by.x, by.y),
    };
    let phase = match phase {
        TouchPhase::Started => "started",
        TouchPhase::Moved => "moved",
        TouchPhase::Ended => "ended",
        TouchPhase::Cancelled => "cancelled",
    };
    format!("{ms}\twheel\t{kind}\t{x:.2},{y:.2}\t{phase}\t{:.1},{:.1}", f32::from(at.x), f32::from(at.y))
}

/// What the Thread's list is in one frame, as far as the log tells it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    /// The item at the top of the list and how far into it the top is.
    pub item: usize,
    pub offset: f32,
    pub up: bool,
    pub room: f32,
    pub pill: bool,
}

/// One frame as a line.
pub(super) fn frame_line(ms: u128, place: &Place) -> String {
    format!("{ms}\tframe\titem={}+{:.1}\tup={}\troom={:.1}\tpill={}", place.item, place.offset, place.up, place.room, place.pill)
}

/// A line that is added to the file. A log of a hand must never stop the window: a line that cannot be written is dropped.
fn append(path: &Path, line: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}

/// A wheel event that fell on the list is told to the log, where there is one.
pub(super) fn wheel(path: Option<&Path>, event: &ScrollWheelEvent) {
    if let Some(path) = path {
        append(path, &wheel_line(now_ms(), event.delta, event.touch_phase, event.position));
    }
}

/// What the last line of frames told, and the frame that is told now: a line is written where something changed. Whether a line was written.
pub(super) fn frame(path: Option<&Path>, last: &mut Option<Place>, place: Place) -> bool {
    let Some(path) = path else { return false };
    if *last == Some(place) {
        return false;
    }
    *last = Some(place);
    append(path, &frame_line(now_ms(), &place));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{point, px};

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-scroll-log-{}-{name}", std::process::id()));
        let _ = std::fs::remove_file(&dir);
        dir
    }

    #[test]
    fn a_wheel_event_is_one_line_of_its_time_kind_delta_phase_and_place() {
        let line = wheel_line(1204, ScrollDelta::Pixels(point(px(0.0), px(8.0))), TouchPhase::Moved, point(px(412.0), px(300.5)));
        assert_eq!(line, "1204\twheel\tpixels\t0.00,8.00\tmoved\t412.0,300.5");
        let line = wheel_line(9, ScrollDelta::Lines(point(0.0, -1.0)), TouchPhase::Started, point(px(10.0), px(20.0)));
        assert_eq!(line, "9\twheel\tlines\t0.00,-1.00\tstarted\t10.0,20.0");
        let line = wheel_line(10, ScrollDelta::Pixels(point(px(-0.5), px(-12.25))), TouchPhase::Ended, point(px(0.0), px(0.0)));
        assert_eq!(line, "10\twheel\tpixels\t-0.50,-12.25\tended\t0.0,0.0");
    }

    #[test]
    fn a_frame_is_one_line_of_the_place_the_scroll_the_room_and_the_pill() {
        let place = Place { item: 14, offset: 36.5, up: true, room: 0.0, pill: true };
        assert_eq!(frame_line(1205, &place), "1205\tframe\titem=14+36.5\tup=true\troom=0.0\tpill=true");
    }

    #[test]
    fn nothing_is_written_where_the_variable_is_not_set() {
        let mut last = None;
        let place = Place { item: 1, offset: 2.0, up: false, room: 0.0, pill: false };
        assert!(!frame(None, &mut last, place), "no path, no line");
        assert_eq!(last, None, "and nothing is kept");
        wheel(None, &ScrollWheelEvent::default());
        let unset = scratch("unset");
        assert!(!unset.exists(), "no file is made for no log");
    }

    #[test]
    fn a_frame_is_written_when_something_of_it_changed_and_not_before() {
        let file = scratch("frames");
        let mut last = None;
        let mut place = Place { item: 3, offset: 10.0, up: false, room: 0.0, pill: false };
        assert!(frame(Some(&file), &mut last, place), "the first frame is told");
        assert!(!frame(Some(&file), &mut last, place), "the same frame again is not");
        place.offset = 11.0;
        assert!(frame(Some(&file), &mut last, place), "a list that went is");
        place.up = true;
        assert!(frame(Some(&file), &mut last, place), "a list that is scrolled up is");
        place.pill = true;
        assert!(frame(Some(&file), &mut last, place), "and the way back that came");
        place.room = 221.0;
        assert!(frame(Some(&file), &mut last, place), "and the room that was kept");
        let told = std::fs::read_to_string(&file).expect("the log was written");
        assert_eq!(told.lines().count(), 5, "five lines: {told}");
        assert!(told.lines().all(|line| line.split('\t').nth(1) == Some("frame")), "each is a frame: {told}");
        let _ = std::fs::remove_file(&file);
    }
}
